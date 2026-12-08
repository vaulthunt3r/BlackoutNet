import fs from 'node:fs';
import path from 'node:path';
import {execFileSync} from 'node:child_process';
const args=process.argv.slice(2);
const option=name=>{const i=args.indexOf(name);return i<0?undefined:args[i+1]};
const root=path.resolve(option('--root')||'.');
const binary=option('--binary');
const report=option('--report');
const identifiers=option('--private-identifiers')?JSON.parse(fs.readFileSync(option('--private-identifiers'),'utf8').replace(/^\uFEFF/,'')):[];
const issues=[];
const forbidden=[
 ['local-user-path',/[a-z]:[\\/]Users[\\/][^\s\\/"'<>\x00]+/i],
 ['local-workspace-path',/[a-z]:[\\/]Coding[\\/]/i],
 ['user-sid',/S-1-5-21-\d+-\d+-\d+-\d+/i],
 ['private-key',/-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----/],
 ['github-token',/\b(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{40,})\b/],
 ['aws-key',/\b(?:AKIA|ASIA)[A-Z0-9]{16}\b/]
];
function inspect(file,content){
 for(const [rule,re] of forbidden){const match=re.exec(content);if(match)issues.push({file,rule,line:content.slice(0,match.index).split('\n').length});}
 const lower=content.toLowerCase();
 if(identifiers.some(v=>typeof v==='string'&&v.length>=6&&lower.includes(v.toLowerCase())))issues.push({file,rule:'known-private-identifier'});
}
function walk(directory){return fs.readdirSync(directory,{withFileTypes:true}).flatMap(entry=>{const file=path.join(directory,entry.name);if(entry.isSymbolicLink())throw Error('Symlink is not permitted in public tree');return entry.isDirectory()?walk(file):[path.relative(root,file).replaceAll('\\','/')];});}
let files=[];
if(binary){
 const bytes=fs.readFileSync(binary);files=[path.basename(binary)];
 inspect(files[0]+':ascii',bytes.toString('latin1'));inspect(files[0]+':utf16',bytes.toString('utf16le'));
}else{
 const manifest=JSON.parse(fs.readFileSync(path.join(root,'scripts/public-files.json'),'utf8'));
 for(const file of [...manifest.files,...manifest.directories])if(!fs.existsSync(path.join(root,file)))issues.push({file,rule:'missing-public-file'});
 const allowed=file=>manifest.files.includes(file)||manifest.directories.some(d=>file.startsWith(d+'/'));
 if(args.includes('--manifest-only'))files=[...manifest.files.filter(f=>fs.existsSync(path.join(root,f))),...manifest.directories.flatMap(d=>walk(path.join(root,d)))];
 else {
  try{files=execFileSync('git',['-C',root,'ls-files','-z'],{encoding:'utf8',stdio:['ignore','pipe','ignore']}).split('\0').filter(Boolean)}catch{files=walk(root)}
 }
 for(const file of files){
  if(!allowed(file)){issues.push({file,rule:'outside-public-manifest'});continue;}
  if(/(^|\/)(data|checks|webview|node_modules|target|\.tools)(\/|$)|\.(?:log|jsonl|etl|dmp|pfx|pem|p12|pdb|exe|dll|zip)$/i.test(file)){issues.push({file,rule:'private-or-generated-artifact'});continue;}
  const data=fs.readFileSync(path.join(root,file));inspect(file,data.toString('utf8'));
  if(file.endsWith('.md')){
   const body=data.toString('utf8');
   for(const link of body.matchAll(/\]\(([^)\n]+)\)/g)){
    const target=link[1];if(/^(https?:|mailto:|#)/.test(target))continue;
    const resolved=path.resolve(root,path.dirname(file),target.split('#')[0]);
    if(!fs.existsSync(resolved))issues.push({file,rule:'broken-local-link',target});
   }
  }
 }
}
const result={date:new Date().toISOString().slice(0,10),filesChecked:files.length,findings:issues,knownIdentifierScan:identifiers.length>0,scope:binary?'Uncompressed binary strings':'Public source tree',limitation:'Pattern scanning supplements an explicit file allowlist; it does not prove absence of every possible personal datum.'};
if(report)fs.writeFileSync(report,JSON.stringify(result,null,2)+'\n');
console.log(JSON.stringify(result,null,2));
if(issues.length)process.exitCode=1;
