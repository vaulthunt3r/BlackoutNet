// Run cargo metadata --offline --filter-platform x86_64-pc-windows-gnu
// --format-version 1 > checks/cargo-metadata.json before this script.
import {readFile,readdir,writeFile} from 'node:fs/promises';
import path from 'node:path';
const sections=[];
const missing=[];
async function add(label,directory,license){
 const files=(await readdir(directory,{withFileTypes:true})).filter(f=>f.isFile()&&/^(licen[cs]e|copying|copyright|notice)([._-]|$)/i.test(f.name));
 const parts=await Promise.all(files.map(async f=>`${f.name}\n${await readFile(path.join(directory,f.name),'utf8')}`));
 if(!parts.length){
  const fallback=label.startsWith('Rust: webview2-com')?'licenses/webview2-rs.txt':label.startsWith('Rust: alloc-stdlib')?path.join(directory,'../alloc-no-stdlib-3.0.0/LICENSE'):label.startsWith('Rust: selectors')?path.join(directory,'../cssparser-0.37.0/LICENSE'):label.startsWith('npm: @hugeicons/core-free-icons')?'node_modules/@hugeicons/react/LICENSE.md':null;
  if(fallback)parts.push(`Shared upstream license text (${license})\n${await readFile(fallback,'utf8')}`);
 }
 if(label.startsWith('Rust: ')){const [,name,version]=label.split(' ');parts.push(`Unmodified crate source: https://static.crates.io/crates/${name}/${name}-${version}.crate`);}
 sections.push(`${'='.repeat(72)}\n${label}\nDeclared license: ${license||'See included text'}\n\n${parts.join('\n\n')}`);
 if(!parts.length)missing.push(label);
}
const root=JSON.parse(await readFile('package.json','utf8'));
const seen=new Set();
async function npm(name){
 if(seen.has(name))return;seen.add(name);
 const directory=path.resolve('node_modules',name);
 const p=JSON.parse(await readFile(path.join(directory,'package.json'),'utf8'));
 await add(`npm: ${p.name} ${p.version}`,directory,p.license);
 for(const dep of Object.keys(p.dependencies||{}))await npm(dep);
}
for(const name of Object.keys(root.dependencies))await npm(name);
const metadata=JSON.parse((await readFile('checks/cargo-metadata.json','utf8')).replace(/^\uFEFF/,''));
const reachable=new Set();
const nodes=new Map(metadata.resolve.nodes.map(n=>[n.id,n]));
function visit(id){if(reachable.has(id))return;reachable.add(id);for(const d of nodes.get(id)?.deps||[])visit(d.pkg);}
visit(metadata.resolve.root);
for(const p of metadata.packages.filter(p=>p.source&&reachable.has(p.id)).sort((a,b)=>a.name.localeCompare(b.name)))await add(`Rust: ${p.name} ${p.version}`,path.dirname(p.manifest_path),p.license);
await writeFile('licenses/third-party.txt','BlackoutNet '+root.version+' — dependency notices\nIncludes runtime and build dependencies for the Windows target.\nReact Bits has a separate license in react-bits.txt.\n\n'+sections.join('\n\n'));
console.log(JSON.stringify({packages:sections.length,withoutRootLicenseFile:missing}));
