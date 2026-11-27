#!/usr/bin/env python3
"""Run Retro Diffusion generations for entries in the art-prompt manifest.

generate_art_prompts.py decides WHAT to draw; this script spends the
money: it POSTs each picked entry to the RD API, saves every returned
image under art-prompts/raw/<id>/, and records the id as done in
art-prompts/generated.json (tracked: the ledger of PAID work only -
batches merely claimed by the generator's --record live in
art-prompts/emitted.json and do not block generation here).

    # free dry run: what would these cost?
    python scripts/rd_generate.py sheet-farm-animals --dry-run
    # generate (ids may be prefixes; entries come straight from the generator)
    python scripts/rd_generate.py sheet-farm-animals
    # regenerate something already done (new seed, new output dir suffix)
    python scripts/rd_generate.py sheet-farm-animals --force

Token: $RETRODIFFUSION_API_KEY, else ~/.config/retrodiffusion/token.
Never commit the token.

Each run writes art-prompts/raw/<id>/<n>.png (or .gif/.webp, by content)
plus meta.json (prompt, request, response metadata, cost, timestamp) so a
sheet can be re-sliced later without paying again. Stdlib only.

Entries with a `reference_image_path` in their request send that image as
`reference_images` (style matching); two-stage rd_advanced_animation
entries need --input-image.

Concurrency: a file lock (art-prompts/generated.json.lock) serializes
runs that share this checkout, so two invocations can't both see an id
as unfinished and pay for it twice. It does NOT coordinate across
separate git worktrees or clones, which have independent working
copies of generated.json - don't run this script against the same
manifest ids from two worktrees at once.
"""
import argparse
import base64
import json
import os
import sys
import time
import urllib.error
import urllib.request


ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
STATE = os.path.join(ROOT, "art-prompts", "generated.json")
LOCK = STATE + ".lock"
RAW = os.path.join(ROOT, "art-prompts", "raw")
API = "https://api.retrodiffusion.ai/v1/inferences"
CREDITS = "https://api.retrodiffusion.ai/v1/inferences/credits"
# Hard stop per invocation unless --max-usd raises it: a typo in the id
# filter shouldn't be able to drain the balance.
DEFAULT_MAX_USD = 2.00


def lock(f):
    """Exclusive lock on an open file, blocking. fcntl doesn't exist on
    Windows (where this mostly runs), msvcrt doesn't elsewhere."""
    if os.name == "nt":
        import msvcrt
        while True:
            try:
                f.seek(0)
                msvcrt.locking(f.fileno(), msvcrt.LK_LOCK, 1)  # retries ~10s itself
                return
            except OSError:
                continue
    import fcntl
    fcntl.flock(f, fcntl.LOCK_EX)


def unlock(f):
    if os.name == "nt":
        import msvcrt
        f.seek(0)
        msvcrt.locking(f.fileno(), msvcrt.LK_UNLCK, 1)
    else:
        import fcntl
        fcntl.flock(f, fcntl.LOCK_UN)


def token():
    t = os.environ.get("RETRODIFFUSION_API_KEY")
    if t:
        return t.strip()
    path = os.path.expanduser("~/.config/retrodiffusion/token")
    try:
        with open(path, encoding="utf-8") as f:
            return f.read().strip()
    except OSError:
        sys.exit("no token: set RETRODIFFUSION_API_KEY or write it to " + path)


def call(url, body=None):
    # no Idempotency-Key: the API rejects it on synchronous calls
    # ("idempotency_async_required")
    headers = {"X-RD-Token": token(), "Content-Type": "application/json"}
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(url, data=data, headers=headers,
                                 method="POST" if data else "GET")
    try:
        with urllib.request.urlopen(req, timeout=300) as r:
            return json.load(r)
    except urllib.error.HTTPError as e:
        raise RuntimeError(f"RD API {e.code}: {e.read().decode(errors='replace')[:500]}") from None


def load_manifest():
    """Every entry, done ones included (for --force). Dewdrop has no
    generator script: prompts.json is hand-maintained and IS the
    manifest."""
    with open(os.path.join(ROOT, "art-prompts", "prompts.json"), encoding="utf-8") as f:
        return json.load(f)["prompts"]


def from_raw(want):
    """Entries rebuilt from saved raw/<id>/meta.json for paid ids whose
    prompt has since changed (so they're no longer in the manifest): a
    --force redo then sends exactly the old request, never a newer one."""
    out = []
    try:
        names = sorted(os.listdir(RAW))
    except OSError:
        return out
    for d in names:
        if d != want and not d.startswith(want + "-"):
            continue
        try:
            with open(os.path.join(RAW, d, "meta.json"), encoding="utf-8") as f:
                m = json.load(f)
        except (OSError, json.JSONDecodeError):
            continue
        if m.get("id") != d or any(e["id"] == d for e in out):
            continue  # a --force re-run's timestamped dir: same id as its original
        out.append({"id": d, "tier": "", "group": "raw", "title": d, "prompt": m["prompt"],
                    "request": m["request"], "est_cost_usd": m.get("balance_cost") or 0.0,
                    "notes": "rebuilt from raw meta.json"})
    return out


def load_done():
    try:
        with open(STATE, encoding="utf-8") as f:
            d = json.load(f)
        return set(d.get("done", d) if isinstance(d, dict) else d)
    except (OSError, json.JSONDecodeError):
        return set()


def save_done(done):
    with open(STATE, "w", encoding="utf-8") as f:
        json.dump({"done": sorted(done)}, f, indent=1)
        f.write("\n")


def is_two_stage(e):
    return e["request"]["prompt_style"].startswith("rd_advanced_animation")


def response_blobs(r):
    """Every image in a response, decoded to bytes. Two delivery modes:
    inline base64_images; hosted URLs under output_urls / output_images
    (the edit/inpaint/outpaint styles return base64_images empty and
    deliver only by URL). URLs win nothing when base64 is present - they
    host the same outputs - so they're a fallback, not an extra."""
    out = []
    for b64 in r.get("base64_images") or []:
        try:
            out.append(base64.b64decode(b64))
        except ValueError:
            print(f"  warning: undecodable base64_images entry skipped")
    if out:
        return out
    for u in r.get("output_urls") or r.get("output_images") or []:
        if isinstance(u, dict):
            u = u.get("url") or u.get("image_url")
        if not isinstance(u, str):
            continue
        try:
            if u.startswith(("http://", "https://")):
                with urllib.request.urlopen(u, timeout=120) as resp:
                    out.append(resp.read())
            else:
                out.append(base64.b64decode(u))
        except (OSError, ValueError) as err:
            print(f"  warning: output image fetch failed: {err}")
    return out


def body_for(e, check_cost=False, input_image=None):
    b = dict(e["request"])
    b["prompt"] = e["prompt"]
    ref = b.pop("reference_image_path", None)
    if ref:
        with open(os.path.join(ROOT, ref), "rb") as f:
            b["reference_images"] = [base64.b64encode(f.read()).decode("ascii")]
    if check_cost:
        b["check_cost"] = True
    if is_two_stage(e):
        if not input_image:
            sys.exit(f"{e['id']}: two-stage animation needs --input-image "
                     f"(see notes: {e['notes']})")
        with open(input_image, "rb") as f:
            b["input_image"] = base64.b64encode(f.read()).decode("ascii")
    return b


def run(args):
    entries = load_manifest()
    done = load_done()
    picked = []
    for want in args.ids:
        hits = [e for e in entries if e["id"] == want or e["id"].startswith(want + "-")]
        if not hits:
            hits = from_raw(want)
        if not hits:
            sys.exit(f"no manifest entry matches {want!r} (see generate_art_prompts.py)")
        for e in hits:
            if e["id"] in done and not args.force:
                print(f"skip {e['id']}: already generated (--force to redo)")
                continue
            picked.append(e)
    if not picked:
        return

    # price the whole batch first: check_cost is free
    total = 0.0
    for e in picked:
        try:
            c = call(API, body_for(e, check_cost=True, input_image=args.input_image))
        except RuntimeError as err:
            sys.exit(f"{e['id']}: pricing failed: {err}")
        cost_val = c.get("balance_cost")
        if cost_val is None:
            cost_val = c.get("credit_cost")
        if cost_val is None:
            sys.exit(f"{e['id']}: check_cost response has no balance_cost or "
                     f"credit_cost, refusing to assume $0: {json.dumps(c)[:300]}")
        e["_cost"] = cost_val
        total += cost_val
        print(f"{e['id']:44s} {e['request']['prompt_style']:32s} ${cost_val:.2f}"
              f" (manifest est ${e['est_cost_usd']:.2f})")
    try:
        bal = call(CREDITS).get("balance")
    except RuntimeError:
        bal = "?"
    print(f"total ${total:.2f}; balance ${bal}")
    if args.dry_run:
        return
    if total > args.max_usd:
        sys.exit(f"batch ${total:.2f} > --max-usd {args.max_usd:.2f}; raise it to proceed")

    failed = []
    for e in picked:
        out = os.path.join(RAW, e["id"])
        if os.path.exists(out) and args.force:
            out += time.strftime("-%Y%m%d%H%M%S")
        os.makedirs(out, exist_ok=True)
        t0 = time.time()
        try:
            r = call(API, body_for(e, input_image=args.input_image))
        except RuntimeError as err:
            # one bad entry (e.g. a size the style can't do - check_cost
            # doesn't validate sizes) shouldn't sink the rest of the batch
            print(f"{e['id']}: FAILED {err}")
            failed.append(e["id"])
            if not os.listdir(out):
                os.rmdir(out)
            continue
        blobs = response_blobs(r)
        if not blobs:
            print(f"{e['id']}: FAILED no images in response: "
                  + json.dumps({k: v for k, v in r.items() if k != 'base64_images'})[:500])
            failed.append(e["id"])
            continue
        want = e["request"].get("num_images", 1)
        if len(blobs) < want:
            print(f"  warning: asked for {want} images, got {len(blobs)}")
        for i, raw in enumerate(blobs):
            # animation styles can answer with a GIF; name files by content
            ext = "gif" if raw[:4] == b"GIF8" else "webp" if raw[8:12] == b"WEBP" else "png"
            with open(os.path.join(out, f"{i}.{ext}"), "wb") as f:
                f.write(raw)
        meta = {k: v for k, v in r.items() if k not in ("base64_images", "output_images")}
        meta.update({"id": e["id"], "prompt": e["prompt"], "request": e["request"],
                     "generated_at": time.strftime("%Y-%m-%dT%H:%M:%S"),
                     "seconds": round(time.time() - t0, 1)})
        with open(os.path.join(out, "meta.json"), "w", encoding="utf-8") as f:
            json.dump(meta, f, indent=1)
            f.write("\n")
        done.add(e["id"])
        save_done(done)
        print(f"{e['id']}: {len(blobs)} image(s) -> {os.path.relpath(out, ROOT)} "
              f"(${r.get('balance_cost', '?')}, {meta['seconds']}s, balance left "
              f"${r.get('remaining_balance', '?')})")

    if failed:
        sys.exit(f"{len(failed)} failed (not recorded as done): {', '.join(failed)}")


def main():
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("ids", nargs="+", help="manifest ids or id prefixes (e.g. sheet-farm-animals)")
    ap.add_argument("--dry-run", action="store_true", help="check_cost only, spend nothing")
    ap.add_argument("--force", action="store_true", help="regenerate ids already marked done")
    ap.add_argument("--max-usd", type=float, default=DEFAULT_MAX_USD,
                    help="refuse if the checked cost exceeds this (default %(default)s)")
    ap.add_argument("--input-image", metavar="PNG",
                    help="source still for two-stage adv-* animations (see each entry's notes "
                         "for which P0 output it expects)")
    args = ap.parse_args()

    os.makedirs(os.path.dirname(LOCK), exist_ok=True)
    with open(LOCK, "a+") as lock_f:
        # serializes runs sharing this checkout so two processes can't both
        # see an id as unfinished and pay for it (see module docstring)
        lock(lock_f)
        try:
            run(args)
        finally:
            unlock(lock_f)


if __name__ == "__main__":
    main()
