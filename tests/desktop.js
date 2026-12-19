const scenario=location.hash.slice(1);
localStorage.setItem('lang',scenario.startsWith('en')?'en':'zh');
let receive_error=null,live=false,pending=false,offer=null,action=null;
const entries=[
 {id:1,file:true,guest:true,name:'项目文档.pdf',size:425315,digest:'0a71dd9f'},
 {id:2,file:false,guest:true,name:'',size:32,digest:'39f520ef'},
 {id:3,file:true,guest:false,name:'photo.jpg',size:937223,digest:'f635e102'}
];
window.__TAURI__={core:{invoke:async(cmd,opt)=>{
 if(cmd==='release_info'&&!opt.check)return {version:'0.3.2',windows:true,repo:'yemuysy/lanbridge'};
 if(cmd==='networks')return [{ip:'192.0.2.15',name:'Wi-Fi'},{ip:'127.0.0.1',name:'loopback'}];
 if(cmd==='discover')return ['https://192.0.2.16:51236'];
 if(cmd==='approve' && opt.code==='654321'){pending=false;live=true;return}
 if(cmd==='begin')return {fingerprint:'abcdef01'.repeat(8),pin:'123456',url:'https://192.0.2.15:51236',qr:['101','010','101']};
 if(cmd==='receive_file'){
  if(!offer||opt.key!==offer.key)throw 'removed';
  action=opt.action;
  if(action==='save')return false;
  if(action==='memory'){offer={...offer,waiting:false,offset:1048576};return true}
  if(action==='reject'){offer=null;return true}
  throw 'invalid';
 }
 if(cmd==='view')return {receive_error,offer,remaining:1200,pending:pending?"654321":null,connected:live,peer:live?'192.0.2.16':null,items:live?[...entries]:[]};
 if(cmd==='stop')return;
 throw 'failed';
}}};
window.addEventListener('load',async()=>{
 const wait=()=>new Promise(r=>setTimeout(r,40));
 const eq=(v,k)=>{if(!v)throw Error(k)};
 try{
 await wait();eq(!$('start').hidden,'start');
 $('collapse').click();eq($('sidebar').hidden,'collapse');$('collapse').click();
 $('openSettings').click();
 eq($('settings').open&&$('settingsLang').value===lang,'settings');
 if(!$('remember').checked)$('remember').click();
 $('closeSettings').click()
 eq(!$('visible').checked,'opt-in');
 $('discover').click();await wait();eq($('peers').textContent.includes('192.0.2.16'),'nearby');$('nearClose').click();
 $('startBtn').click();await wait();eq(!$('wait').hidden&&$('pin').textContent==='123456','code');
 eq($('fingerprint').textContent.length===64,'fingerprint');
 pending=true;await poll();
 eq(!$('approval').hidden && $('checkCode').textContent==='654321' && document.activeElement===$('reject'),'approval');
 $('approve').click();await wait();eq(!$('exchange').hidden&&$('list').children.length===2,'connected');
 offer={key:'sample',name:'测试 文档 Test archive.zip',size:10485760,offset:0,waiting:true,can_buffer:false};
 await poll();eq(!$('offer').hidden && $('offerMemory').disabled && $('offerNo').textContent===t('declineFile'),'file decision');
 eq($('offerButtons').scrollWidth<=$('offerButtons').clientWidth,'actions fit');
 $('offerSave').click();await wait();eq(action==='save'&&!$('offer').hidden,'save canceled');
 offer={...offer,can_buffer:true};await poll();$('offerMemory').click();await wait();
 eq(action==='memory'&&$('offerMemory').hidden&&$('offerNo').textContent===t('cancelTransfer'),'buffer');
 $('offerNo').click();eq($('confirm').open,'cancel prompt');$('cancelStop').click();eq(!!offer,'keep upload');
 $('offerNo').click();$('end').click();await wait();eq(action==='reject'&&!offer&&view.connected,'cancel transfer only');
 offer={key:'other',name:'Test.zip',size:10485760,offset:0,waiting:true,can_buffer:true};
 await poll();$('offerNo').click();await wait();eq(!offer&&view.connected&&$('offer').hidden,'decline file only');
 $('recent').click();eq($('recList').children.length===4,'history')
 $('erase').click();$('end').click();await wait();eq(records.length===0,'erase')
 $('recClose').click();
 $('openSettings').click();$('remember').click();$('closeSettings').click();
 for(const reason of ['diskFull','writeDenied']){
   receive_error=reason;await poll();
   eq(!$('receiveError').hidden&&$('receiveError').textContent.includes(t(reason)),'write failure');
 }
 receive_error=null;await poll();eq($('receiveError').hidden,'retry')
 $('connectView').click();$('renew').click();eq($('confirm').open,'renew confirm');$('cancelStop').click();$('transferView').click()
 $('outbox').click();eq($('list').children.length===1,'sent');$('inbox').click();
 $('openSettings').click();
 $('settingsLang').value=lang==='zh'?'en':'zh';$('settingsLang').dispatchEvent(new Event('change'));
 eq(localStorage.getItem('lang')===lang,'language');
 $('settingsLang').value=lang==='zh'?'en':'zh';$('settingsLang').dispatchEvent(new Event('change'));
 $('closeSettings').click();
 $('stop').click();eq($('confirm').open,'confirm');$('cancelStop').click();
 if(!scenario.includes('send')){$('stop').click();$('end').click();await wait()}
 eq(document.body.scrollWidth<=innerWidth,'overflow');
 document.body.dataset.qa='pass';
 }catch(e){document.body.dataset.qa=String(e)}
});
