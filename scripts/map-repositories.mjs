// Local architecture index. Read the current workspace without importing sibling code.
import {execFileSync} from "node:child_process";
import {lstatSync, readFileSync, mkdirSync, writeFileSync} from "node:fs";
import {fileURLToPath} from "node:url";
import {join} from "node:path";

const root = fileURLToPath(new URL("../../",import.meta.url));
const output = join(root,"hexu-core","exports");
const repos = ["brand","site","hexu","hexu-backend","hexu-cli","hexu-cloud","hexu-core",
  "hexu-paseo","hexu-plugins","hexu-runner","hexu-server","hexu-ui"];

// These numbers match the human-reviewed tracks in docs/code-map.md.
// Treat path routing as a recommendation that requires owner review.
function lane(repo,path) {
  const match = re => re.test(path);
  if (repo === "brand" || repo === "site") return 20;
  if (repo === "hexu-plugins") return 9;
  if (["hexu-runner","hexu-backend","hexu-cloud","hexu-core"].includes(repo)) return 19;
  if (repo === "hexu") {
    if (match(/^(installer\/|install\.sh)/)) return 7;
    if (match(/^plugins\/(manager|shared-board)\//)) return 17;
    if (match(/^plugins\//)) return 18;
    if (match(/^examples\//)) return 9;
    return 20;
  }
  if (repo === "hexu-cli") return match(/install|migrate|updates|releases|PKGBUILD/) ? 7 : 6;
  if (repo === "hexu-server") return match(/^(scripts|porffor|deps|mk|\.github)\/|wasm/) ? 9 : 8;
  if (repo === "hexu-ui") {
    if (match(/^(mobile|web)\//)) return 5;
    if (match(/install|release|update\.rs|^\.github|^scripts\//)) return 7;
    if (match(/^src\/(client|daemon_socket|protocol|device_auth|host|turbopaseo|port_forward|tp3_|deep_link)/)) return 1;
    if (match(/statistics|account|budget|usage|fs_stats|storage\.rs|subscriptions/)) return 2;
    if (match(/history|scratch|session_import|agent_data|agent_graph|paseo_tables|timeline|compaction|search|transcript/)) return 3;
    if (match(/terminal|cua|dictation|clipboard|audio|media|sound|mic_picker|microvm|processes|wayland|macos\/|windows\/|linux\//)) return 5;
    return 4;
  }
  if (repo === "hexu-paseo") {
    if (match(/^plugins\/[^/]*(provider|usage-source)|^packages\/plugin\/src\/server\/(acp|provider)/)) return 10;
    if (match(/^plugins\/(tailscale|cloudflared)/)) return 15;
    if (match(/^(plugin-examples|plugins|packages\/plugin)\//)) return 14;
    if (match(/^packages\/(protocol|client|relay)\//)) return 15;
    if (match(/^packages\/workflows\//)) return 12;
    if (!match(/^packages\/server\//)) return 16;
    if (match(/\/agent\/(providers?[-/]|plugin-provider|plugin-agent-process)/)) return 10;
    if (match(/timeline|agent-storage|database|receipt|subscriptions|import-session|session-import|agent-catalog|agent-messages|provider-history|persistence|migrations/)) return 11;
    if (match(/terminal|supervisor|process-launcher|managed-process|restart-recovery|worker-owner|daemon-worker|\/tasks\/|tree-kill/)) return 12;
    if (match(/workspace|worktree|checkout|forge|git[-/]|\/services\/|file[-/]|\/files\/|directory|archive|\/diff\//)) return 13;
    if (match(/socket|relay|network|tunnel|pairing|authenticat|access|\/sync\/|ipc|admission|daemon-keypair|connected-host/)) return 15;
    return 14;
  }
  throw Error(repo);
}

const owners = [
  "", "Client transport and codec", "Usage, budgets and storage", "History and projections",
  "Native UI and plugin adapters", "Mobile, web and native devices", "CLI and host operations",
  "Install, update and migration", "Gateway and process supervision", "SDK, runtime and distribution",
  "Harness and usage sources", "Durable history and receipts", "Runner and jobs",
  "Workspace, files and Forge", "Agent services, MCP and automation", "Protocol, relay and sync",
  "Upstream clients and platform", "Manager, Memory and Board", "First-party add-ons",
  "Staged contracts and owners", "Release, site and brand"
];
const signals = {
  database:/\b(?:rusqlite|sqlite\w*|indexedDB|DatabaseSync)\b|\.db\b/i,
  files:/\b(?:writeFile\w*|readFile\w*|OpenOptions|File::open|fs::|localStorage|AsyncStorage)/,
  processes:/\b(?:spawn|execFile|Command::new|child_process|subprocess|create_process|pty)\b/,
  events:/\b(?:subscribe\w*|publish\w*|emit|broadcast|EventEmitter|onMessage|replay)\b/,
  network:/\b(?:websocket\w*|TcpStream|UnixStream|fetch|relay|tunnel|connect)\b/i,
  extensions:/\b(?:wasmi|wasm|plugin\w*|mcp\w*|acp)\b/i,
  accounting:/\b(?:pricing|cache_read|cacheRead|tokenUsage|quota|budget|usage)\b/i,
};
const code = /\.(?:[cm]?[jt]sx?|rs|go|c|cpp|cc|h|hpp|m|mm|swift|kt|kts|java|ps1|sh|py|zig|css|html|nix|mk|cjs|svelte|vue|lua|rb|wgsl)$|(?:^|\/)(?:Makefile|Dockerfile|PKGBUILD)$/i;
const files=[], revisions={}, counts={};
for (const repo of repos) {
  const cwd=join(root,repo);
  const git=(...args)=>execFileSync("git",args,{cwd,encoding:"utf8",maxBuffer:16*1024*1024});
  revisions[repo]=git("rev-parse","HEAD").trim();
  const names=new Set(git("ls-files","-z","--cached","--others","--exclude-standard").split("\0").filter(Boolean));
  counts[repo]={paths:names.size,source:0,lines:0};
  for(const path of [...names].sort()){
    const full=join(cwd,path), track=lane(repo,path);
    const stat=lstatSync(full,{throwIfNoEntry:false});
    let type=!stat?"absent":stat.isSymbolicLink()?"link":stat.isDirectory()?"gitlink":
      !stat.isFile()?"special":code.test(path)?"code":/\.mdx?$/i.test(path)?"docs":"data or build input";
    let hits=[],lines=0;
    if(type==="code"){
      const source=readFileSync(full,"utf8");
      if(source.includes("\0")) type="binary";
      else{
        lines=source?(source.match(/\n/g)?.length??0)+Number(!source.endsWith("\n")):0;
        counts[repo].source++;counts[repo].lines+=lines;
        hits=Object.entries(signals).filter(([,pattern])=>pattern.test(source)).map(([k])=>k);
        if(/(^|\/)(tests?|e2e|fixtures?|test-utils)\/|[._-](test|spec)\./.test(path))type="test";
        else if(/^(vendor|deps)\//.test(path))type="vendor or native dependency";
      }
    }
    files.push([repo,path,track,owners[track],type,lines,hits.join(", ")]);
  }
}
mkdirSync(output,{recursive:true});
const data=JSON.stringify({revisions,counts,owners,files}).replaceAll("<","\\u003c");
const template=readFileSync(new URL("./repository-index.html",import.meta.url),"utf8");
writeFileSync(join(output,"repository-index.html"),template.replace("INDEX_DATA",()=>data));
console.table(counts);
console.log(files.length,"paths",new Set(files.map(f=>f[2])).size,"tracks");
console.log("Missing paths:",files.filter(f=>f[4]==="absent").length);
