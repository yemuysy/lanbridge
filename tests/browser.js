// Test-only harness injected by a local test runner, never shipped with the app.
(async()=>{
 const sleep=ms=>new Promise(r=>setTimeout(r,ms));
 async function waitFor(fn){for(let n=0;n<150;n++){if(fn())return;await sleep(90)}throw Error('timeout '+String(fn))}
 function check(v,k){if(!v)throw Error(k)}
 const by=id=>document.getElementById(id);
 await waitFor(()=>by('code')?.value.length===6);
 check(!location.hash,'pin removed');
 by('pairBtn').click();
 await waitFor(()=>by('list').children.length===2);
 check(!by('exchange').hidden,'paired');
 const download=by('list').querySelectorAll('li')[0].querySelector('.plain');
 let saved;
 const orig=HTMLAnchorElement.prototype.click;
 HTMLAnchorElement.prototype.click=function(){saved=this.download};
 download.click();
 await waitFor(()=>saved);check(saved==='welcome.bin','download');
 HTMLAnchorElement.prototype.click=orig;
 by('list').children[1].querySelector('.plain').click();
 await waitFor(()=>by('editor').open);
 check(by('message').value==='Hello, 世界','read text');
 by('cancelText').click();
 by('text').click();by('message').value='你好 from browser';by('send').click();
 await waitFor(()=>by('outbox').textContent.endsWith('1'));
 const dt=new DataTransfer();
 dt.items.add(new File(['guest test file'],'测试.txt'));
 by('pick').files=dt.files;by('pick').dispatchEvent(new Event('change'));
 await waitFor(()=>by('outbox').textContent.endsWith('2'));
 check(by('list').textContent.includes('测试.txt'),'unicode');
 check(document.body.scrollWidth<=window.innerWidth,'overflow');
 by('stop').click();by('end').click();
 await waitFor(()=>!by('join').hidden);
 document.body.dataset.qa='pass';
})().catch(e=>{document.body.dataset.qa=String(e)});
