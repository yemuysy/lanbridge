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
 await sleep(400);
 const download=by('list').querySelectorAll('li')[0].querySelector('.plain');
 let saved;
 const orig=HTMLAnchorElement.prototype.click;
 HTMLAnchorElement.prototype.click=function(){saved=this.download};
 const headerBefore=XMLHttpRequest.prototype.setRequestHeader;
 const sendBefore=XMLHttpRequest.prototype.send;
 let abortRange=false,seenRange=0;
 XMLHttpRequest.prototype.setRequestHeader=function(k,v){
   if(k==='Range'&&v.startsWith('bytes=1048576-')){seenRange++;abortRange=seenRange===1}
   headerBefore.call(this,k,v);
 };
 XMLHttpRequest.prototype.send=function(value){
   if(abortRange){abortRange=false;this.onerror();return}
   sendBefore.call(this,value);
 };
 download.click();
 await waitFor(()=>seenRange===1 && !working);
 by('list').children[0].querySelector('.plain').click();
 await waitFor(()=>saved);
 check(seenRange===2,'download resume');
 XMLHttpRequest.prototype.send=sendBefore;
 XMLHttpRequest.prototype.setRequestHeader=headerBefore;
 check(saved==='welcome.bin','download');
 HTMLAnchorElement.prototype.click=orig;
 by('list').children[1].querySelector('.plain').click();
 await waitFor(()=>by('editor').open);
 check(by('message').value==='Hello, 世界','read text');
 by('cancelText').click();
 Object.defineProperty(navigator,'clipboard',{configurable:true,value:{readText:async()=> '你好 from browser'}});
 by('text').click();by('paste').click();
 await waitFor(()=>by('message').value==='你好 from browser');
 check(by('editor').open,'paste waits for confirmation');by('send').click();
 await waitFor(()=>by('outbox').textContent.endsWith('1'));
 const originalRead=Blob.prototype.arrayBuffer;
 let maxRead=0;
 Blob.prototype.arrayBuffer=function(){
  maxRead=Math.max(maxRead,this.size);
  if(this.size>1048576)throw Error('large read');
  return originalRead.call(this);
 };
 const dt=new DataTransfer();
 const originalSend=XMLHttpRequest.prototype.send;
 let dropped=false, resumedAt=-1;
 XMLHttpRequest.prototype.send=function(data){
   if(data instanceof ArrayBuffer && data.byteLength===1048576 && !dropped && paused && window.firstChunk){
     dropped=true;this.onerror();return;
   }
   if(data instanceof ArrayBuffer && data.byteLength===1048576)window.firstChunk=true;
   originalSend.call(this,data);
 };
 const originalHeader=XMLHttpRequest.prototype.setRequestHeader;
 XMLHttpRequest.prototype.setRequestHeader=function(k,v){
   if(dropped && k==='X-Offset' && resumedAt===-1)resumedAt=Number(v);
   originalHeader.call(this,k,v);
 };
 dt.items.add(new File([new Uint8Array(2097203).fill(77)],'测试.txt'));
 by('pick').files=dt.files;by('pick').dispatchEvent(new Event('change'));
 await waitFor(()=>!by('retryBar').hidden);
 by('retry').click();
 await waitFor(()=>by('outbox').textContent.endsWith('2'));
 check(resumedAt===1048576,'resume offset '+resumedAt);
 XMLHttpRequest.prototype.send=originalSend;
 XMLHttpRequest.prototype.setRequestHeader=originalHeader;
 check(by('list').textContent.includes('测试.txt'),'unicode');
 const large=new DataTransfer();
 large.items.add(new File([new Uint8Array(9*1048576+7).fill(91)],'large.bin'));
 by('pick').files=large.files;by('pick').dispatchEvent(new Event('change'));
 await waitFor(()=>by('outbox').textContent.endsWith('3')&&!working);
 check(maxRead===1048576,'bound on upload reads');
 check(by('list').textContent.includes('large.bin'),'disk upload');
 Blob.prototype.arrayBuffer=originalRead;
 check(document.body.scrollWidth<=window.innerWidth,'overflow');
 await sleep(450); // Let the loopback fixture verify the bytes before revocation.
 by('stop').click();by('end').click();
 await waitFor(()=>!by('join').hidden);
 document.body.dataset.qa='pass';
})().catch(e=>{document.body.dataset.qa=String(e)});
