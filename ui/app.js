'use strict';
const $=id=>document.getElementById(id);
const guest=!window.__TAURI__?.core?.invoke;
const icons={
 bridge:'M4 8h16l-4-4m4 12H4l4 4',device:'M3 4h18v13H3zM8 21h8m-4-4v4',
 sidebar:'M3 4h18v16H3zM10 4v16M6 8h1m-1 4h1',signal:'M2 8q10-9 20 0M5 12q7-6 14 0m-11 4q4-4 8 0m-4 4h.1',
 tray:'M3 14l4-10h10l4 10v6H3zM3 14h5l1 2h6l1-2h5',
 settings:'M3 6h10m4 0h4M3 12h3m4 0h11M3 18h9m4 0h5M17 6a2 2 0 1 1-4 0 2 2 0 0 1 4 0M10 12a2 2 0 1 1-4 0 2 2 0 0 1 4 0M16 18a2 2 0 1 1-4 0 2 2 0 0 1 4 0',
 refresh:'M20 11A8 8 0 1 0 18 18M20 5v6h-6',file:'M5 2h9l5 5v15H5zM14 2v6h5M8 13h8m-8 4h5',
 text:'M4 7V4h16v3m-8-3v16m-4 0h8',power:'M12 2v10M6 6a9 9 0 1 0 12 0',
 info:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 11v6m0-10v.1',
 copy:'M8 8h12v13H8zM4 16V4h12',trash:'M3 6h18M9 6V3h6v3m4 0-1 15H6L5 6m5 4v7m4-7v7'
};
function icon(e,k){
 const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),p=document.createElementNS(ns,'path');
 svg.setAttribute('viewBox','0 0 24 24');svg.setAttribute('aria-hidden','true');p.setAttribute('d',icons[k]);
 svg.append(p);e.replaceChildren(svg);return e
}
function el(tag,txt,cls){const n=document.createElement(tag);if(txt!==undefined)n.textContent=txt;if(cls)n.className=cls;return n}
const invoke=(cmd,args={})=>window.__TAURI__.core.invoke(cmd,args);
readPreferences(!guest);
let paused=null,partial=null,expiry,records=[]
if(!guest)try{records=JSON.parse(localStorage.getItem('records')||'[]').slice(0,50)}catch{}
function rememberItems(data){
 if(guest||!remember||!data.peer)return
 const known=new Set((view?.items||[]).map(x=>x.id))
 const incoming=data.items.filter(x=>!known.has(x.id)).map(x=>[new Date().toISOString(),data.peer,x.size,x.guest])
 if(!incoming.length)return
 const updated=[...incoming,...records].slice(0,50)
 try{localStorage.setItem('records',JSON.stringify(updated));records=updated}catch{notify('historySave')}
}
function showRecords(){
 const list=$('recList');list.replaceChildren()
 const counts=new Map()
 for(const [,ip] of records)counts.set(ip,(counts.get(ip)||0)+1)
 if(!records.length)list.append(el('p',t('emptyRecent')))
 else list.append(el('strong',t('peers')+' · '+[...counts].sort((a,b)=>b[1]-a[1]).slice(0,3).map(([ip,n])=>ip+' × '+n).join(' · ')))
 for(const [time,ip,n,received] of records)list.append(el('p',new Date(time).toLocaleString(zh()?'zh-CN':'en')+' · '+ip+' · '+t(received?'inbox':'outbox')+' · '+bytes(n)))
}
$('recent').onclick=()=>{showRecords();$('records').showModal()}
$('recClose').onclick=()=>$('records').close()
$('erase').onclick=()=>confirmAction('erase','eraseHint','erase',()=>{localStorage.removeItem('records');records=[];showRecords()})
$('renew').onclick=()=>confirmAction('renew','renewHint','renew',async()=>{
 const w=await invoke('renew')
 reset(null);active=w;armPoll();draw(w.qr);$('pin').textContent=w.pin;$('url').textContent=w.url
 view={connected:false,remaining:300,items:[]};page='wait';render()
})
let pollTimer=null, deciding=false;
let active=null,token='',view=null,page=guest?'join':'start',section='inbox',links=[],notice=null;
let job=null,polling=false,missed=0,epoch=0,draft=false,hideTimer;
const bytes=n=>n<1024?n+' B':n<1048576?(n/1024).toFixed(1)+' KiB':(n/1048576).toFixed(1)+' MiB';
function notify(key,success=false){
 clearTimeout(hideTimer);
 notice=key?(Object.hasOwn(messages,String(key))?String(key):'failed'):null;
 $('notice').hidden=!notice;$('notice').className=success?'ok':'';
 $('notice').textContent=notice?t(notice):'';
 if(success)hideTimer=setTimeout(()=>notify(null),4500)
}
function button(label,handler,art){
 const b=el('button',art?undefined:t(label),art?'iconButton':'plain');
 b.setAttribute('aria-label',t(label));b.title=t(label);
 if(art)b.append(icon(el('i'),art));b.onclick=handler;return b
}
function draw(rows){
 const c=$('qr'),n=rows.length+8,scale=8;c.height=c.width=n*scale;
 const ctx=c.getContext('2d');ctx.fillStyle='white';ctx.fillRect(0,0,c.width,c.height);
 ctx.fillStyle='#101216';rows.forEach((r,y)=>[...r].forEach((x,j)=>{if(x==='1')ctx.fillRect((j+4)*scale,(y+4)*scale,scale,scale)}));
}
function options(){
 const prev=$('ip').value;
 $('ip').replaceChildren(...links.map(n=>new Option(n.ip+'  ·  '+(n.name==='loopback'?t('local'):n.name),n.ip)));
 if(links.some(n=>n.ip===prev))$('ip').value=prev;
 $('startBtn').disabled=!links.length;networkNote();
}
function networkNote(){
 const local=!$('ip').value||$('ip').value==='127.0.0.1';
 $('discover').disabled=local||scanning;$('visible').disabled=local;
 if(local)$('visible').checked=false;
 $('networkNote').textContent=t($('ip').value==='127.0.0.1'?'localNote':'lanNote')}
function countdown(){
 const secs=view?.remaining||0;
 $('time').textContent=view?t(view.connected?'remaining':'waitingHint')+' '+String(Math.floor(secs/60)).padStart(2,'0')+':'+String(secs%60).padStart(2,'0'):'';
}
function render(){
 document.documentElement.lang=zh()?'zh-CN':'en';
 $('lang').hidden=!guest;$('lang').value=lang;$('lang').setAttribute('aria-label',t('language'));
 document.querySelectorAll('[data-t]').forEach(n=>n.textContent=t(n.dataset.t));
 document.body.classList.toggle('paired',!!view?.connected);
 $('fingerprint').textContent=page==='wait'?active?.fingerprint||'':'';
 $('approve').hidden=guest;
 $('reject').textContent=t(guest?'cancel':'reject');
 $('checkCode').textContent=view?.pending||'';
 $('approvalNote').textContent=guest?t('guestCheck'):t('hostCheck',{ip:view?.peer||''});
 for(const k of ['start','join','connected','exchange','wait','approval'])$(k).hidden=page!==k;
 $('title').textContent=t(page==='exchange'?'transfers':'connection');
 $('recent').hidden=guest;$('renew').hidden=guest||!view?.connected;
 $('stop').hidden=!view;
 $('transferView').disabled=!view?.connected;
 $('connectView').classList.toggle('selected',page!=='exchange');$('transferView').classList.toggle('selected',page==='exchange');
 $('collapse').title=t($('sidebar').hidden?'show':'hide');$('collapse').setAttribute('aria-label',$('collapse').title);
 $('rescan').title=t('rescan');$('rescan').setAttribute('aria-label',t('rescan'));
 $('qr').setAttribute('aria-label',t('scan'));$('code').setAttribute('aria-label',t('pin'));
 $('message').setAttribute('aria-label',t('text'));$('pick').setAttribute('aria-label',t('selectFile'));
 $('peer').textContent=view?.peer||t(view?'waiting':'idle');
 $('peerState').textContent=t(view?.connected?'paired':view?'waiting':'disabled');
 $('connectedPeer').textContent=t('connectedTo',{address:view?.peer||''});
 if(notice)$('notice').textContent=t(notice);
 if(page==='start')options();
 renderOffer();
 if(page==='exchange')renderList();
 countdown();
}
function renderOffer(){
 const failure=guest?null:view?.receive_error;
 const message=failure?t('receiveAgain',{reason:t(failure)}):'';
 if($('receiveError').textContent!==message){
   $('receiveError').hidden=!message;
   $('receiveError').textContent=message;
 }
 const o=guest?null:view?.offer;
 $('offer').hidden=!o;
 if(!o){$('offerFile').textContent='';$('offerState').textContent='';return}
 $('offerFile').textContent=o.name+' · '+bytes(o.size);
 $('offerState').textContent=o.waiting?t(o.can_buffer?'receiveHelp':'bufferFull'):t('receivingFile',{done:bytes(o.offset),size:bytes(o.size)});
 $('offerNo').textContent=t(o.waiting?'declineFile':'cancelTransfer');
 $('offerMemory').hidden=$('offerSave').hidden=!o.waiting;
 $('offerMemory').disabled=deciding||!o.can_buffer;
 $('offerNo').disabled=$('offerSave').disabled=deciding;
}
async function decide(key,action){
 if(guest||deciding||view?.offer?.key!==key)return;
 const before=epoch;
 deciding=true;renderOffer();
 try{
   const accepted=await invoke('receive_file',{key,action});
   if(before===epoch&&accepted){notify(null);await poll()}
 }catch(e){if(before===epoch)notify(e)}
 finally{deciding=false;renderOffer()}
}
$('offerSave').onclick=()=>decide(view?.offer?.key,'save');
$('offerMemory').onclick=()=>decide(view?.offer?.key,'memory');
$('offerNo').onclick=()=>{
 const o=view?.offer;
 if(!o)return;
 if(o.waiting)decide(o.key,'reject');
 else confirmAction('cancelReceive','cancelReceiveNote','cancelTransfer',()=>decide(o.key,'reject'));
};
function renderList(){
 const data=view?.items||[];
 const incoming=data.filter(m=>m.guest!==guest),outgoing=data.filter(m=>m.guest===guest);
 const list=section==='inbox'?incoming:outgoing;
 for(const k of ['inbox','outbox']){
   $(k).textContent=t(k)+'  '+(k==='inbox'?incoming:outgoing).length;
   $(k).classList.toggle('active',section===k);$(k).setAttribute('aria-pressed',String(section===k));
 }
 $('capacity').textContent=t('memory',{used:(data.reduce((a,b)=>a+b.size,0)/1048576).toFixed(1)});
 $('empty').hidden=list.length>0;$('nothing').textContent=t(section==='inbox'?'noReceived':'noSent');
 $('emptyHint').textContent=t(section==='inbox'?'receiveHint':'sentHint');
 $('list').replaceChildren(...list.map(item=>{
   const row=el('li'),summary=el('div'),label=item.file?item.name:t('text')+' #'+item.id;
   row.dataset.item=item.id;
   const name=el('strong',label);name.title=label;
   summary.append(name,el('p',bytes(item.size)+' · '+item.digest.slice(0,8)));
   row.append(icon(el('i',undefined,'fileIcon'),item.file?'file':'text'),summary);
   row.append(button('info',()=>{$('filename').textContent=label;$('hash').textContent=item.digest;$('detail').showModal()},'info'));
   if(item.saved)summary.append(el('p',t('receivedOnDisk')));
   else if(item.guest!==guest)row.append(button(item.file?(guest&&partial?.digest===item.digest?'resume':'save'):'readText',()=>receive(item)));
   if(!guest)row.append(button('remove',()=>confirmAction('forget','forgetNote','remove',async()=>{
     await invoke('remove',{id:item.id});await poll();
   }),'trash'));
   return row;
 }));
}
function confirmAction(title,note,label,action){
 for(const [id,key] of [['confirmTitle',title],['confirmNote',note],['end',label]]){
   $(id).dataset.t=key;$(id).textContent=t(key)
 }
 $('end').onclick=async()=>{$('confirm').close();try{await action()}catch(e){notify(e)}};
 $('confirm').showModal();$('cancelStop').focus()
}
function armPoll(){
 if(pollTimer===null)pollTimer=setInterval(poll,1200);
}
function reset(key){
 clearInterval(pollTimer);pollTimer=null;
 paused=null;$('retryName').textContent='';$('retryBar').hidden=true;
 $('visible').checked=false;
 if(key!=='rejoin')partial=null;else{clearTimeout(expiry);expiry=setTimeout(()=>partial=null,300000)}
 epoch++;if(job)job.abort();job=null;
 for(const dialog of document.querySelectorAll('dialog[open]'))dialog.close();
 for(const k of ['message','code','pick'])$(k).value='';
 $('hash').textContent='';$('pin').textContent='';$('url').textContent='';$('qr').width=240;
 $('list').replaceChildren();view=null;active=null;token='';missed=0;page=guest?'join':'start';section='inbox';
 $('progress').hidden=true;notify(key);render()
}
async function api(path,init={}){
 const ctl=new AbortController(),timer=setTimeout(()=>ctl.abort(),6500);
 try{
   const response=await fetch(path,{...init,headers:{...(token?{Authorization:'Bearer '+token}:{}),...init.headers},cache:'no-store',signal:ctl.signal,credentials:'omit'});
   if(response.status===204)return;
   const result=await response.json();
   if(!response.ok)throw result.error||'failed';
   return result
 }catch(err){throw typeof err==='string'?err:'lost'}
 finally{clearTimeout(timer)}
}
async function poll(){
 if(polling||!(guest?token:active))return;
 const before=epoch;polling=true;
 try{
   const data=guest?await api('/items'):await invoke('view');
   if(before!==epoch)return;
   if(missed)notify(null);missed=0;
   const fresh=!view?.connected&&data.connected;
   const pending=data.pending && data.pending!==view?.pending;
   const changed=!view||data.items.length!==view.items.length||data.items.some((v,i)=>v.id!==view.items[i].id);
   rememberItems(data);view=data;
   if(pending){
     $('pin').textContent='';$('qr').width=240;page='approval';notify(null);render();
     $('reject').focus();
   }else if(fresh){page='exchange';section='inbox';$('pin').textContent='';$('qr').width=240;notify(null);render()}
   else if(changed)render();
   else{renderOffer();countdown();}
 }catch(e){
   if(before!==epoch)return;
   if(e==='lost'&&++missed<30){notify(e)}else reset(e==='rejoin'?'rejoin':'disconnected')
 }finally{polling=false}
}
async function rescan(){
 try{links=await invoke('networks');options();notify(null)}catch(e){notify(e)}
}
async function start(){
 $('startBtn').disabled=true;notify(null);
 try{
   active=await invoke('begin',{ip:$('ip').value,visible:$('visible').checked});epoch++;armPoll();
   draw(active.qr);$('pin').textContent=active.pin;$('url').textContent=active.url;
   view={connected:false,remaining:300,items:[]};page='wait';render();await poll()
 }catch(e){notify(e)}
 finally{$('startBtn').disabled=false}
}
async function pair(e){
 e.preventDefault();$('pairBtn').disabled=true;notify(null);
 try{
  const response=await api('/join',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({pin:$('code').value})});
  token=response.token;clearTimeout(expiry);epoch++;armPoll();$('code').value='';await poll()
 }catch(e){notify(e)}finally{$('pairBtn').disabled=false}
}
function stop(){
 confirmAction('exit','wipe','stop',async()=>{
    if(guest){try{await api("/leave",{method:"POST"})}catch{reset("disconnected");return}}else await invoke("stop");
    reset(null)
 })
}
function showProgress(value){
 $('progress').hidden=false;
 if(typeof value==='number'){$('bar').value=value;$('percent').textContent=value+'%'}
 else{$('bar').removeAttribute('value');$('percent').textContent=t(value)}
 $('bar').setAttribute('aria-label',t('processing'))
}
async function downloadParts(item,stamp){
 if(!item.file||item.size<=1048576)return transfer(item)
 if(!partial||partial.digest!==item.digest)partial={digest:item.digest,offset:0,buffer:new Uint8Array(item.size)}
 const current=partial
 try{
 while(current.offset<item.size){
 if(epoch!==stamp||!token)throw 'disconnected'
 const end=Math.min(current.offset+1048576,item.size)-1
 const chunk=await transfer(item,null,{start:current.offset,end})
 if(chunk.byteLength!==end-current.offset+1)throw 'hash'
 current.buffer.set(new Uint8Array(chunk),current.offset)
 current.offset+=chunk.byteLength
 }
 partial=null
 if(sha256(current.buffer.buffer)!==item.digest)throw 'hash'
 return current.buffer.buffer
 }catch(e){if(epoch===stamp)renderList();throw e}
}
function transfer(file,data,range,part){
 if(job)throw 'busy';
 return new Promise((resolve,reject)=>{
  const x=new XMLHttpRequest();job=x;
  x.open(data?'POST':'GET',part?'/chunk':data?'/upload':'/data/'+file.id);
  x.timeout=180000;if(range)x.setRequestHeader('Range','bytes='+range.start+'-'+range.end);
  x.setRequestHeader('Authorization','Bearer '+token);
  if(part){
    x.setRequestHeader('X-Transfer',part.id);
    x.setRequestHeader('X-Offset',String(part.offset));
  }else if(data){
    x.setRequestHeader('X-Kind',file?'file':'text');
    if(file)x.setRequestHeader('X-Name',encodeURIComponent(file.name));
    x.setRequestHeader('X-Digest',sha256(data))
  }else x.responseType='arraybuffer';
  const progress=data?x.upload:x;
  progress.onprogress=e=>{const total=e.total||file?.size;if(total)showProgress(Math.min(100,Math.round(part?(part.offset+e.loaded)/file.size*100:range?(range.start+e.loaded)/file.size*100:e.loaded/total*100)))};
  x.onabort=()=>reject('aborted');x.ontimeout=()=>reject('timeout');x.onerror=()=>reject('failed');
  x.onload=()=>{
    if(x.status!==(range?206:200)){
      let reason=x.status===413?'size':x.status===404?'removed':'failed';
      if(data)try{reason=JSON.parse(x.responseText).error||reason}catch{}
      if(reason==='bufferFull')reason='receiverFull';
      else if(reason==='diskFull')reason='remoteFull';
      else if(['writeDenied','write','exists'].includes(reason))reason='remoteWrite';
      reject(reason);return
    }
    if(!range&&!data&&sha256(x.response)!==file.digest){reject('hash');return}
    resolve(x.response);
  };
  showProgress(range?Math.round(range.start/file.size*100):0);x.send(data||null)
 }).finally(()=>{job=null;$('progress').hidden=true})
}
const partBytes=1024*1024;
async function readPart(file,at,stamp){
 if(stamp!==epoch||!token)throw 'disconnected';
 const end=Math.min(file.size,at+partBytes);
 const bytes=await file.slice(at,end).arrayBuffer().catch(()=>{throw 'read'});
 if(stamp!==epoch||!token)throw 'disconnected';
 if(bytes.byteLength!==end-at)throw 'read';
 return bytes;
}
async function fileDigest(file,stamp){
 const state=sha256.create();
 let canceled=false;
 const task={abort:()=>{canceled=true}};
 job=task;showProgress('preparingFile');
 try{
   for(let at=0;at<file.size;at+=partBytes){
     const chunk=await readPart(file,at,stamp);
     if(canceled)throw 'aborted';
     state.update(new Uint8Array(chunk));
   }
   return state.hex();
 }finally{if(job===task){job=null;$('progress').hidden=true}}
}
async function uploadParts(file,stamp) {
 const hash=await fileDigest(file,stamp);
 if(stamp!==epoch||!token)throw 'disconnected';
 const same=paused?.digest===hash && paused.name===file.name;
 if(paused&&!same)throw 'pausedUpload';
 const id=same?paused.id:Array.from(crypto.getRandomValues(new Uint8Array(16)),n=>n.toString(16).padStart(2,'0')).join('');
 const spec={id,digest:hash,name:file.name,size:file.size};
 paused={...spec,file};
 $('retryBar').hidden=true;
 try{
   const resume=()=>api('/resume',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(spec)});
   let reply=await resume();
   if(reply.waiting){
     let canceled=false;
     const waiting={abort:()=>{canceled=true}};
     if(stamp!==epoch||!token)throw 'disconnected';
     job=waiting;showProgress('awaitHost');
     try{
       while(reply.waiting){
         await new Promise(r=>setTimeout(r,800));
         if(stamp!==epoch||!token)throw 'disconnected';
         if(canceled)break;
         reply=await resume();
       }
       if(stamp!==epoch||!token)throw 'disconnected';
       if(canceled){
         await api('/discard',{method:'POST',headers:{'X-Transfer':id}});
         if(stamp===epoch)paused=null;
         throw 'aborted';
       }
     }finally{if(job===waiting){job=null;$('progress').hidden=true}}
   }
   let {offset}=reply;
   if(!Number.isSafeInteger(offset)||offset<0||offset>file.size)throw 'invalid';
   while(offset<file.size){
     if(stamp!==epoch||!token)throw 'disconnected';
     const data=await readPart(file,offset,stamp);
     const end=offset+data.byteLength;
     const response=await transfer(file,data,null,{id,offset});
     if(JSON.parse(response).offset!==end)throw 'invalid';
     offset=end;
   }
   if(epoch===stamp){paused=null;$('retryName').textContent=''}
 }catch(e){
   if(epoch===stamp && (e==='declinedFile'||!paused)){
     paused=null;$('retryBar').hidden=true;$('retryName').textContent='';throw e;
   }
   if(epoch===stamp){
     $('retryName').textContent=file.name;
     $('retryBar').hidden=false;
   }
   throw ['failed','lost','timeout','aborted'].includes(e)?'retryNote':e;
 }
}
let working=false;
async function work(fn){
 if(working)return;
 const previous=epoch;
 working=true;$('file').disabled=$('text').disabled=true;
 notify(null);
 try{await fn(previous)}catch(e){if(epoch===previous)notify(e)}
 finally{working=false;$('file').disabled=$('text').disabled=false;$('pick').value=''}
}
async function send(file,text){
 await work(async stamp=>{
   if(guest){
     if(file&&file.size>67108864)throw 'size';
     if(file&&paused&&file!==paused.file)throw 'pausedUpload';
     if(file && file.size>partBytes)await uploadParts(file,stamp);
     else {
       const data=file?await readPart(file,0,stamp):new TextEncoder().encode(text);
       if(!file&&data.byteLength>32768)throw 'size';
       if(stamp!==epoch)return;
       await transfer(file,data);
     }
   }else if(file){if(!await invoke('send_file'))return}
   else await invoke('send_text',{text});
   if(stamp!==epoch)return;
   if(!file)$('message').value='';
   section='outbox';renderList();notify('sent',true);await poll()
 })
}
async function receive(item){
 await work(async stamp=>{
   if(!guest&&item.file){
    if(await invoke('save',{id:item.id})&&stamp===epoch)notify('saved',true);return
   }
   const raw=guest?await downloadParts(item,stamp):await invoke('read_text',{id:item.id});
   if(stamp!==epoch)return;
   if(!item.file){openText(guest?new TextDecoder().decode(raw):raw);return}
   const href=URL.createObjectURL(new Blob([raw],{type:'application/octet-stream'}));
   const a=el('a');a.href=href;a.download=item.name;document.body.append(a);a.click();a.remove();
   setTimeout(()=>URL.revokeObjectURL(href),60000);notify('downloaded',true)
 })
}
async function copy(value,source,announce=true){
 try{await navigator.clipboard.writeText(value);if(announce)notify('copied',true);return true}catch{
   if(!source.isConnected)return false;
   const temp=el('textarea');temp.value=value;source.parentNode.append(temp);temp.select();
   let result=false;try{result=document.execCommand('copy')}catch{}temp.remove();
   if(announce)notify(result?'copied':'copyManual',result);
   if(!result&&source.select)source.select();return result
 }
}
function labelEditor(){
 $('editorTitle').textContent=t(draft?'sendText':'text');
 $('send').textContent=t(draft?'send':'copy');$('cancelText').textContent=t(draft?'cancel':'close');
}
function openText(value){
 draft=value===undefined;
 $('paste').hidden=!draft;$('pasteStatus').textContent='';
 labelEditor();
 $('message').readOnly=!draft;$('message').value=value??'';
 $('editor').showModal();$('message').focus()
}
$('paste').onclick=async()=>{
 const before=epoch;
 try{
   const text=await navigator.clipboard.readText();
   if(before!==epoch||!draft||!$('editor').open)return;
   if(new TextEncoder().encode(text).length>32768){$('pasteStatus').textContent=t('size');return}
   $('message').value=text;$('pasteStatus').textContent='';$('message').focus()
 }catch{$('pasteStatus').textContent=t('pasteFailed');$('message').focus()}
};
$('retry').onclick=()=>{if(paused)send(paused.file)};
$('discard').onclick=async()=>{
 if(working||!paused)return;
 const current=paused;
 try{
   await api('/discard',{method:'POST',headers:{'X-Transfer':current.id}});
   if(paused===current){paused=null;$('retryName').textContent='';$('retryBar').hidden=true;notify(null)}
 }catch(e){notify(e)}
};
$('approve').onclick=async()=>{
 if(!view?.pending||guest)return;
 $('approve').disabled=true;
 try{await invoke('approve',{code:view.pending});await poll()}
 catch(e){notify(e)}
 finally{$('approve').disabled=false}
};
$('reject').onclick=async()=>{
 try{if(guest)await api('/leave',{method:'POST'});else await invoke('stop');reset(null)}
 catch(e){if(guest)reset('disconnected');else notify(e)}
};
let peerEpoch=0, peerResults=null, peerDeadline=0, scanning=false;
function peerNotice(key, address=''){
 const message=$('peerNotice');
 message.dataset.key=key||'';message.dataset.address=address;
 message.textContent=key?t(key,{address}):'';
 message.hidden=!key;
}
function forgetPeers(){
 ++peerEpoch;clearTimeout(peerDeadline);
 if(peerResults)invoke('discard_peers',{batch:peerResults.batch}).catch(()=>{});
 peerResults=null;
 $('peers').replaceChildren();
 peerNotice(null);
}
function expirePeers(){
 const focused=$('peers').contains(document.activeElement);
 forgetPeers();peerNotice('peerExpired');
 if(focused)$('scanAgain').focus();
}
async function pairInBrowser(results,index){
 if(guest||peerResults!==results||results.used||!$('nearby').open)return;
 if(results.ip!==$('ip').value){expirePeers();return}
 results.used=true;
 for(const b of $('peers').querySelectorAll('.pairPeer'))b.disabled=true;
 peerNotice('openingPeer',results.urls[index]);
 $('nearClose').focus();
 try{
   await invoke('open_peer',{batch:results.batch,index});
   if(peerResults===results){
     clearTimeout(peerDeadline);
     $('peers').replaceChildren();
     peerNotice('openedPeer',results.urls[index]);
   }
 }catch(e){
   if(peerResults!==results)return;
   if(e==='peerExpired'){expirePeers();return}
   peerNotice('openFailed');
 }
}
function labelPeer(pair,copyButton,url){
 pair.textContent=t('pairInBrowser');
 pair.title=pair.textContent+' · '+url;copyButton.title=t('copy')+' · '+url;
 for(const b of [pair,copyButton])b.setAttribute('aria-label',b.title);
}
function renderPeers(results){
 const area=$('peers');
 area.replaceChildren();
 if(!results.urls.length){peerNotice('noPeers');return}
 results.urls.forEach((url,index)=>{
   const row=el('li',undefined,'nearRow');
   const address=el('code',url);
   const pair=button('pairInBrowser',()=>pairInBrowser(results,index));
   pair.classList.add('pairPeer');
   const copyButton=button('copy',async()=>{
     const ok=await copy(url,address,false);
     if(peerResults===results)peerNotice(ok?'copied':'copyManual');
   },'copy');
   labelPeer(pair,copyButton,url);
   row.append(address,pair,copyButton);area.append(row);
 });
}
async function nearby(){
 const ip=$('ip').value;
 if(guest||view||scanning||!ip||ip==='127.0.0.1')return;
 forgetPeers();
 const request=peerEpoch;
 scanning=true;
 $('scanAgain').disabled=$('discover').disabled=true;
 if(!$('nearby').open)$('nearby').showModal();
 peerNotice('searching');
 try{
   const {batch,urls}=await invoke('discover',{ip});
   if(request!==peerEpoch||!$('nearby').open||ip!==$('ip').value){
     invoke('discard_peers',{batch}).catch(()=>{});
     if(request===peerEpoch)expirePeers();
     return;
   }
   const results={batch,urls,ip,used:false};
   peerResults=results;
   peerNotice(null);renderPeers(results);
   if(urls.length)peerDeadline=setTimeout(()=>{if(peerResults===results)expirePeers()},30000);
 }catch(e){if(request===peerEpoch)peerNotice(e==='peerExpired'?'peerExpired':'discoveryFailed')}
 finally{scanning=false;$('scanAgain').disabled=false;networkNote()}
}
$('nearby').onclose=forgetPeers;
$('nearClose').onclick=()=>$('nearby').close();
$('discover').onclick=$('scanAgain').onclick=nearby;
document.querySelectorAll('[data-icon]').forEach(n=>icon(n,n.dataset.icon));
function updateLabels(){
 const top=$('scroll').scrollTop;
 const area=document.querySelector('body>main'),offset=area.scrollTop;
 const restore=restoreControl();
 render();
 if($('nearby').open){
   const {key,address}=$('peerNotice').dataset;
   peerNotice(key,address);
   for(const row of $('peers').children)labelPeer(row.children[1],row.children[2],row.firstChild.textContent);
 }
 if($('editor').open)labelEditor();
 if($('records').open)showRecords();
 $('scroll').scrollTop=top;area.scrollTop=offset;
 if(!document.querySelector('dialog[open]'))restore();
}
function restoreControl(){
 const control=document.activeElement;
 const row=control?.closest('li[data-item]');
 const position=row?[...row.querySelectorAll('button')].indexOf(control):-1;
 return ()=>{
   const current=row?document.querySelector('li[data-item="'+row.dataset.item+'"]')?.querySelectorAll('button')[position]:control;
   if(current?.isConnected && current!==document.body && current.getClientRects().length && !current.disabled)current.focus({preventScroll:true});
   else if(!document.querySelector('dialog[open]'))($('approval').hidden?$('collapse'):$('reject')).focus({preventScroll:true});
 };
}
if(guest){
 $('lang').onchange=e=>{
   const value=e.target.value;
   savePreference('lang',value);
   if(prefsError){lang=value;notify('tabOnly')}
   else if(notice==='tabOnly')notify(null);
   updateLabels()
 };
 window.addEventListener('languagechange',()=>{if(lang==='auto')updateLabels()});
}
$('rescan').onclick=rescan;$('ip').onchange=networkNote;$('startBtn').onclick=start;
$('collapse').onclick=()=>{$('sidebar').hidden=!$('sidebar').hidden;$('collapse').setAttribute('aria-expanded',String(!$('sidebar').hidden));render()};
$('pair').onsubmit=pair;$('stop').onclick=stop;
$('cancelStop').onclick=()=>$('confirm').close();
$('connectView').onclick=()=>{page=view?.pending?'approval':view?.connected?'connected':view?'wait':'start';render()};
$('transferView').onclick=$('showTransfer').onclick=()=>{page='exchange';render()};
$('copyUrl').onclick=()=>copy($('url').textContent,$('url'));
$('copyHash').onclick=async()=>{if(await copy($('hash').textContent,$('hash')))$('detail').close()};
$('close').onclick=()=>$('detail').close();
for(const k of ['inbox','outbox'])$(k).onclick=()=>{section=k;renderList()};
$('file').onclick=()=>guest?$('pick').click():send(true);
$('pick').onchange=()=>{const f=$('pick').files[0];if(f)send(f)};
$('text').onclick=()=>openText();$('cancelText').onclick=()=>$('editor').close();
$('send').onclick=async()=>{
 const msg=$('message').value;
 if(!draft){if(await copy(msg,$('message')))$('editor').close();return}
 if(!msg.trim()){$('message').focus();return}
 $('editor').close();await send(null,msg)
};
$('cancelJob').onclick=()=>job?.abort();
document.addEventListener('keydown',e=>{
 if(!guest&&(e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='b'&&!document.querySelector('dialog[open]')){
 e.preventDefault();$('collapse').click()
 }
});
document.body.classList.toggle('guest',guest);
if(guest){
 if(/^#\d{6}$/.test(location.hash)){$('code').value=location.hash.slice(1);history.replaceState(null,'',location.pathname)}
}else{
 // Only the desktop loads settings. The guest server does not expose this asset.
 const script=document.createElement('script');
 script.src='settings.js';script.onerror=()=>notify('failed');document.head.append(script);
 invoke("stop").catch(()=>{}).finally(rescan)
}
render();
