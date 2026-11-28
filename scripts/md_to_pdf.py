#!/usr/bin/env python3
"""Print a kid-readable markdown doc to PDF for the designer's scans.

The designer answers on paper and sends scans back, so question lists
(design/QUESTIONS.md and friends) need a clean printable sheet: real
checkbox squares they can tick with a pen, one question per line, no
jargon. This converts the small markdown subset those docs use
(headers, `- [ ]` items, **bold**, *italic*, paragraphs) into a styled
HTML page and hands it to headless Chrome/Edge for the PDF.

Usage:
    python scripts/md_to_pdf.py design/QUESTIONS.md [out.pdf]

Default output is the input path with a .pdf suffix. Chrome is found on
PATH or in the usual Windows install dirs; override with --browser.
"""

import html
import os
import re
import shutil
import subprocess
import sys
import tempfile

CHROME_CANDIDATES = [
    r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
    r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
]

INLINE = re.compile(r"(\*\*.+?\*\*|\*[^*\n]+?\*)")


def inline(text):
    """Escape HTML, then restore **bold** and *italic*."""
    out = html.escape(text)
    out = re.sub(r"\*\*(.+?)\*\*", r"<b>\1</b>", out)
    out = re.sub(r"\*(.+?)\*", r"<i>\1</i>", out)
    return out


def markdown_to_html(md):
    body = []
    para = []

    def flush_para():
        if para:
            body.append(f"<p>{inline(' '.join(para))}</p>")
            para.clear()

    for raw in md.splitlines():
        line = raw.rstrip()
        if not line.strip():
            flush_para()
            continue
        m = re.match(r"^(#{1,4})\s+(.*)", line)
        if m:
            flush_para()
            level = len(m.group(1))
            body.append(f"<h{level}>{inline(m.group(2))}</h{level}>")
            continue
        m = re.match(r"^[-*]\s+\[( |x|X)\]\s+(.*)", line)
        if m:
            flush_para()
            checked = " checked" if m.group(1).lower() == "x" else ""
            body.append(
                f'<li class="q"><span class="box{checked}"></span>'
                f"{inline(m.group(2))}</li>"
            )
            continue
        m = re.match(r"^[-*]\s+(.*)", line)
        if m:
            flush_para()
            body.append(f"<li>{inline(m.group(1))}</li>")
            continue
        para.append(line.strip())
    flush_para()
    return "\n".join(body)


CSS = """
@page { margin: 18mm 16mm; }
* { box-sizing: border-box; }
body { font-family: Georgia, 'Times New Roman', serif; color: #1c2b1c;
       line-height: 1.55; font-size: 12.5pt; margin: 0; }
h1 { font-size: 22pt; margin: 0 0 4pt; color: #274a27; }
h2 { font-size: 15pt; margin: 18pt 0 6pt; color: #2f5d33;
     border-bottom: 1.5pt solid #b9cfae; padding-bottom: 3pt;
     page-break-after: avoid; }
h3 { font-size: 13pt; margin: 12pt 0 4pt; color: #3a633e;
     page-break-after: avoid; }
h4 { font-size: 12pt; margin: 10pt 0 4pt; }
p { margin: 6pt 0; }
ul { margin: 4pt 0 10pt; padding-left: 0; list-style: none; }
li { margin: 7pt 0; padding-left: 26pt; position: relative; }
li.q .box { position: absolute; left: 2pt; top: 4pt; width: 12pt;
            height: 12pt; border: 1.6pt solid #33502f; border-radius: 2pt; }
li.q .box.checked { background: #33502f; }
li.q .box.checked::after { content: "\\2713"; color: #fff;
            position: absolute; left: 0; top: -3pt; font-size: 12pt; }
.note { background: #f4f0dc; border: 1pt solid #d8cf9a; border-radius: 6pt;
        padding: 8pt 10pt; margin: 10pt 0; font-size: 11.5pt; }
"""


def find_browser(override):
    if override:
        return override
    for c in CHROME_CANDIDATES:
        if os.path.exists(c):
            return c
    for name in ("chrome", "chrome.exe", "msedge", "msedge.exe"):
        p = shutil.which(name)
        if p:
            return p
    sys.exit("no Chrome/Edge found - pass --browser PATH")


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    browser = None
    if "--browser" in sys.argv:
        browser = sys.argv[sys.argv.index("--browser") + 1]
    if not args:
        sys.exit(__doc__)
    src = args[0]
    out = args[1] if len(args) > 1 else os.path.splitext(src)[0] + ".pdf"

    with open(src, encoding="utf-8") as f:
        md = f.read()
    title = ""
    for line in md.splitlines():
        if line.startswith("# "):
            title = line[2:].strip()
            break

    page = f"""<!doctype html><html><head><meta charset="utf-8">
<title>{html.escape(title or 'Questions')}</title><style>{CSS}</style>
</head><body>
<div class="note"><b>For the designer:</b> answer on paper or tell a
grown-up - any answer is a good answer, and "I don't know yet" counts!
Tick the box when it's answered.</div>
{markdown_to_html(md)}
</body></html>"""

    with tempfile.NamedTemporaryFile(
        "w", suffix=".html", delete=False, encoding="utf-8"
    ) as f:
        f.write(page)
        html_path = f.name
    try:
        subprocess.run(
            [
                find_browser(browser),
                "--headless=new",
                "--disable-gpu",
                "--no-pdf-header-footer",
                f"--print-to-pdf={os.path.abspath(out)}",
                "--print-to-pdf-no-header",
                f"file:///{html_path.replace(os.sep, '/')}".replace("file:////", "file:///"),
            ],
            check=True,
            capture_output=True,
            timeout=120,
        )
    finally:
        os.unlink(html_path)
    print(f"wrote {out}")


if __name__ == "__main__":
    main()
