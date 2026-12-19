const fs=require('node:fs'), assert=require('node:assert/strict'),vm=require('node:vm');
const read=f=>fs.readFileSync(f,'utf8');
const v=JSON.parse(read('tauri.conf.json')).version;
assert.equal(read('Cargo.toml').match(/^version\s*=\s*"([^"]+)/m)[1],v);
assert.ok(read('src/versions.rs').includes('env!("CARGO_PKG_VERSION")'));
const settings=read('ui/settings.js');
new vm.Script(settings);
assert.ok(settings.includes("invoke('release_info', { check: false })"));
assert.ok(read('ui/settings.html').includes('src="settings.js"'));
assert.ok(!read('ui/settings.html').includes('src="app.js"'));
assert.ok(!read('src/lib.rs').includes('"/settings.js"'));
for(const [doc,locale] of [['README.md','en'],['README.zh-CN.md','zh-CN']]){
 const refs=[...read(doc).matchAll(/!\[([^\]]+)\]\((docs\/screenshots\/[^)]+)\)/g)];
 assert.ok(new Set(refs.map(m=>m[2])).size>=2,doc);
 for(const [,alt,path] of refs){
   assert.ok(alt && path.startsWith('docs/screenshots/'+locale+'/'));
   const b=fs.readFileSync(path);
   assert.ok(b.subarray(1,4).toString()==='PNG' && b.length>5000);
 }
}
console.log('Ready / 检查通过',v);
