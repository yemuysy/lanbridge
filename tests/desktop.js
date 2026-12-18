const scenario=location.hash.slice(1);
localStorage.setItem('lang',scenario.startsWith('en')?'en':'zh');
let live=false,pending=false;
const entries=[
 {id:1,file:true,guest:true,name:'项目文档.pdf',size:425315,digest:'0a71dd9f'},
 {id:2,file:false,guest:true,name:'',size:32,digest:'39f520ef'},
 {id:3,file:true,guest:false,name:'photo.jpg',size:937223,digest:'f635e102'}
];
window.__TAURI__={core:{invoke:async(cmd,opt)=>{
 if(cmd==='networks')return [{ip:'192.0.2.15',name:'Wi-Fi'},{ip:'127.0.0.1',name:'loopback'}];
 if(cmd==='discover')return ['https://192.0.2.16:51236'];
 if(cmd==='approve' && opt.code==='654321'){pending=false;live=true;return}
 if(cmd==='begin')return {fingerprint:'abcdef01'.repeat(8),pin:'123456',url:'https://192.0.2.15:51236',qr:['101','010','101']};
 if(cmd==='view')return {remaining:1200,pending:pending?"654321":null,connected:live,peer:live?'192.0.2.16':null,items:live?entries:[]};
 if(cmd==='stop')return;
 throw 'failed';
}}};
window.addEventListener('load',async()=>{
 const wait=()=>new Promise(r=>setTimeout(r,40));
 const eq=(v,k)=>{if(!v)throw Error(k)};
 try{
 await wait();eq(!$('start').hidden,'start');
 $('collapse').click();eq($('sidebar').hidden,'collapse');$('collapse').click();
 $('recent').click();if(!$('remember').checked)$('remember').click();$('recClose').click()
 eq(!$('visible').checked,'opt-in');
 $('discover').click();await wait();eq($('peers').textContent.includes('192.0.2.16'),'nearby');$('nearClose').click();
 $('startBtn').click();await wait();eq(!$('wait').hidden&&$('pin').textContent==='123456','code');
 eq($('fingerprint').textContent.length===64,'fingerprint');
 pending=true;await poll();
 eq(!$('approval').hidden && $('checkCode').textContent==='654321' && document.activeElement===$('reject'),'approval');
 $('approve').click();await wait();eq(!$('exchange').hidden&&$('list').children.length===2,'connected');
 $('recent').click();eq($('recList').children.length===4,'history')
 $('erase').click();$('end').click();await wait();eq(records.length===0,'erase')
 $('remember').click();$('recClose').click()
 $('connectView').click();$('renew').click();eq($('confirm').open,'renew confirm');$('cancelStop').click();$('transferView').click()
 $('outbox').click();eq($('list').children.length===1,'sent');$('inbox').click();
 $('lang').value=lang==='zh'?'en':'zh';$('lang').dispatchEvent(new Event('change'));
 eq(localStorage.getItem('lang')===lang,'language');
 $('lang').value=lang==='zh'?'en':'zh';$('lang').dispatchEvent(new Event('change'));
 $('stop').click();eq($('confirm').open,'confirm');$('cancelStop').click();
 if(!scenario.includes('send')){$('stop').click();$('end').click();await wait()}
 eq(document.body.scrollWidth<=innerWidth,'overflow');
 document.body.dataset.qa='pass';
 }catch(e){document.body.dataset.qa=String(e)}
});
