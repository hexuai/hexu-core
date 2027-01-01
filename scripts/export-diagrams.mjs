// Export from Git objects, never from a mix of the checkout and an older revision.
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const git = (...args) => execFileSync("git", args, { encoding: "utf8" });
const escape = text => text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");

function diagrams(revision) {
  const files = git("ls-tree", "-r", "--name-only", revision).split("\n");
  const charts = [];
  for (const file of files.filter(name => name.endsWith(".md"))) {
    const text = git("show", revision + ":" + file);
    for (const match of text.matchAll(/^```mermaid\n([\s\S]+?)^```[ \t]*$/gm)) {
      const code = match[1].trimEnd();
      const headings = [...text.slice(0, match.index).matchAll(/^#+ (.+)$/gm)];
      const title = headings.at(-1)?.[1] ?? file;
      const detail = /^(sequenceDiagram|stateDiagram)/.test(code) || title === "Moving between agents and environments";
      const level = file === "docs/diagrams.md" ? 1 : detail ? 3 : 2;
      charts.push({ title, level, file, code });
    }
  }
  if (!charts.length) throw new Error("No Mermaid diagrams found at " + revision);
  return charts.sort((a, b) => a.level - b.level);
}

function render(charts) {
  const dir = mkdtempSync(join(tmpdir(), "hexu-charts-"));
  try {
    const input = join(dir, "source.md");
    writeFileSync(input, charts.map(c => "```mermaid\n" + c.code + "\n```").join("\n\n"));
    execFileSync("mmdc", ["-i", input, "-o", join(dir, "charts.md"), "-j", "4", "--no-font-embed", "-t", "neutral"], {stdio:"inherit"});
    charts.forEach((chart, i) => {
      const svg = readFileSync(join(dir, "charts-" + (i + 1) + ".svg"));
      const box = svg.toString().match(/viewBox="([^"]+)"/)?.[1].split(/ +/).map(Number);
      if (!box?.[2]) throw new Error("Missing viewBox for " + chart.title);
      chart.width = Math.ceil(box[2]);
      chart.src = "data:image/svg+xml;base64," + svg.toString("base64");
    });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

function page(charts, revision) {
  const levels = ["", "System overview", "Components", "Lifecycle and decisions"];
  let nav = "", main = "";
  charts.forEach(({title, level, file, code, src, width}, i) => {
    if (level !== charts[i - 1]?.level) nav += `<h2>${level} · ${levels[level]}</h2>`;
    const id = "view-" + (i + 1);
    nav += `<a href="#${id}">${escape(title)}</a>`;
    main += `<article id="${id}"><small>${levels[level]} / ${escape(file)}</small>
<h2>${escape(title)}</h2><div><button style="--width:${width}px" aria-label="Toggle full size for ${escape(title)}" aria-pressed="false"><img src="${src}" alt="${escape(title)}"></button></div>
<details><summary>Mermaid source</summary><pre>${escape(code)}</pre></details></article>`;
  });
  return `<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Hexu architecture · ${revision.slice(0, 8)}</title>
<style>
*{box-sizing:border-box}body{margin:0;color:#182f36;background:#f4f7f6;font:16px/1.5 system-ui;display:grid;grid-template-columns:19rem minmax(0,1fr)}
nav{background:#112932;color:white;padding:1.4rem;position:sticky;top:0;height:100vh;overflow:auto}
h1{font-size:1.35rem}nav h2{font-size:.88rem;margin:1.5rem 0 .4rem;color:#87e1c7}
a{display:block;color:white;padding:.32rem .45rem;font-size:.9rem;text-decoration:none}
a:hover,a:focus{background:#215764}main{padding:2vw}article{background:white;padding:2vw;margin-bottom:2rem;border:1px solid #d5e4e1;border-radius:.6rem}
article:target{outline:2px solid #21846e}article h2{margin:.3rem 0 1rem}
small{overflow-wrap:anywhere}article small,summary{color:#176c60}summary{cursor:pointer}
div,pre{overflow:auto}button{display:block;width:100%;border:none;background:white;padding:0;cursor:zoom-in}
img{width:100%;max-height:72vh;object-fit:contain}button[aria-pressed=true]{width:max(100%,var(--width));cursor:zoom-out}
button[aria-pressed=true] img{max-height:none}pre{background:#eef5f4;padding:1rem}
@media(max-width:760px){body{display:block}nav{position:static;max-height:40vh}article{padding:1rem}}
@media print{body{display:block;background:white}nav,details{display:none}article{break-inside:avoid;break-after:page;border:0}}
</style><nav><h1>Hexu architecture</h1><small>${charts.length} diagrams · ${revision}</small>${nav}</nav>
<main><p>Click a diagram for full size. Expand its source to copy or edit it.</p>${main}</main>
<script>for(const b of document.querySelectorAll('button')) b.onclick=()=>b.setAttribute('aria-pressed',b.getAttribute('aria-pressed')!=='true')</script></html>`;
}

const output = process.env.HEXU_DIAGRAM_DIR || "exports";
const refs = process.argv.slice(2);
for (const ref of refs.length ? refs : ["HEAD"]) {
  const revision = git("rev-parse", "--verify", "--end-of-options", ref + "^{commit}").trim();
  const charts = diagrams(revision);
  render(charts);
  mkdirSync(output, {recursive:true});
  const path = join(output, "architecture-" + revision.slice(0, 12) + ".html");
  writeFileSync(path, page(charts, revision));
  console.log(path);
}
