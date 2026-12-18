'use strict';
const $=id=>document.getElementById(id);
const guest=!window.__TAURI__?.core?.invoke;
const icons={
 bridge:'M4 8h16l-4-4m4 12H4l4 4',device:'M3 4h18v13H3zM8 21h8m-4-4v4',
 sidebar:'M3 4h18v16H3zM10 4v16M6 8h1m-1 4h1',signal:'M2 8q10-9 20 0M5 12q7-6 14 0m-11 4q4-4 8 0m-4 4h.1',
 tray:'M3 14l4-10h10l4 10v6H3zM3 14h5l1 2h6l1-2h5',
 globe:'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M2 12h20M12 2q-9 10 0 20 9-10 0-20',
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
let lang='auto';try{lang=localStorage.getItem('lang')||'auto'}catch{}
const zh=()=>lang==='zh'||(lang==='auto'&&navigator.language.startsWith('zh'));
const t=(key,args={})=>(messages[key]?.[zh()?0:1]||key).replace(/\{(\w+)\}/g,(_,k)=>String(args[k]??''));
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
function networkNote(){$('networkNote').textContent=t($('ip').value==='127.0.0.1'?'localNote':'lanNote')}
function countdown(){
 const secs=view?.remaining||0;
 $('time').textContent=view?t(view.connected?'remaining':'waitingHint')+' '+String(Math.floor(secs/60)).padStart(2,'0')+':'+String(secs%60).padStart(2,'0'):'';
}
function render(){
 document.documentElement.lang=zh()?'zh-CN':'en';$('lang').value=lang;
 document.querySelectorAll('[data-t]').forEach(n=>n.textContent=t(n.dataset.t));
 document.body.classList.toggle('paired',!!view?.connected);
 for(const k of ['start','join','connected','exchange','wait'])$(k).hidden=page!==k;
 $('title').textContent=t(page==='exchange'?'transfers':'connection');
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
 if(page==='exchange')renderList();
 countdown();
}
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
   const name=el('strong',label);name.title=label;
   summary.append(name,el('p',bytes(item.size)+' · '+item.digest.slice(0,8)));
   row.append(icon(el('i',undefined,'fileIcon'),item.file?'file':'text'),summary);
   row.append(button('info',()=>{$('filename').textContent=label;$('hash').textContent=item.digest;$('detail').showModal()},'info'));
   if(item.guest!==guest)row.append(button(item.file?'save':'readText',()=>receive(item)));
   if(!guest)row.append(button('remove',()=>confirmAction('forget','forgetNote','remove',async()=>{
     await invoke('remove',{id:item.id});await poll();
   }),'trash'));
   return row;
 }));
}
function confirmAction(title,note,label,action){
 $('confirmTitle').textContent=t(title);$('confirmNote').textContent=t(note);$('end').textContent=t(label);
 $('end').onclick=async()=>{$('confirm').close();try{await action()}catch(e){notify(e)}};
 $('confirm').showModal();$('cancelStop').focus()
}
function reset(key){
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
   const changed=!view||data.items.length!==view.items.length||data.items.some((v,i)=>v.id!==view.items[i].id);
   view=data;
   if(fresh){page='exchange';section='inbox';$('pin').textContent='';$('qr').width=240;notify(null);render()}
   else if(changed)render();
   else countdown();
 }catch(e){
   if(before!==epoch)return;
   if(e==='lost'&&++missed<4){notify(e)}else reset('disconnected')
 }finally{polling=false}
}
async function rescan(){
 try{links=await invoke('networks');options();notify(null)}catch(e){notify(e)}
}
async function start(){
 $('startBtn').disabled=true;notify(null);
 try{
   active=await invoke('begin',{ip:$('ip').value});epoch++;
   draw(active.qr);$('pin').textContent=active.pin;$('url').textContent=active.url;
   view={connected:false,remaining:300,items:[]};page='wait';render();await poll()
 }catch(e){notify(e)}
 finally{$('startBtn').disabled=false}
}
async function pair(e){
 e.preventDefault();$('pairBtn').disabled=true;notify(null);
 try{
  const response=await api('/join',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({pin:$('code').value})});
  token=response.token;epoch++;$('code').value='';await poll()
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
function transfer(file,data){
 if(job)throw 'busy';
 return new Promise((resolve,reject)=>{
  const x=new XMLHttpRequest();job=x;
  x.open(data?'POST':'GET',data?'/upload':'/data/'+file.id);
  x.timeout=180000;
  x.setRequestHeader('Authorization','Bearer '+token);
  if(data){
    x.setRequestHeader('X-Kind',file?'file':'text');
    if(file)x.setRequestHeader('X-Name',encodeURIComponent(file.name));
    x.setRequestHeader('X-Digest',sha256(data))
  }else x.responseType='arraybuffer';
  const progress=data?x.upload:x;
  progress.onprogress=e=>{const total=e.total||file?.size;if(total)showProgress(Math.min(100,Math.round(e.loaded/total*100)))};
  x.onabort=()=>reject('aborted');x.ontimeout=()=>reject('timeout');x.onerror=()=>reject('failed');
  x.onload=()=>{
    if(x.status!==200){
      let reason=x.status===413?'size':x.status===404?'removed':'failed';
      if(data)try{reason=JSON.parse(x.responseText).error||reason}catch{}
      reject(reason);return
    }
    if(!data&&sha256(x.response)!==file.digest){reject('hash');return}
    resolve(x.response);
  };
  showProgress(0);x.send(data||null)
 }).finally(()=>{job=null;$('progress').hidden=true})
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
     const data=file?await file.arrayBuffer():new TextEncoder().encode(text);
     if(!file&&data.byteLength>32768)throw 'size';
     if(stamp!==epoch)return;
     await transfer(file,data);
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
   const raw=guest?await transfer(item):await invoke('read_text',{id:item.id});
   if(stamp!==epoch)return;
   if(!item.file){openText(guest?new TextDecoder().decode(raw):raw);return}
   const href=URL.createObjectURL(new Blob([raw],{type:'application/octet-stream'}));
   const a=el('a');a.href=href;a.download=item.name;document.body.append(a);a.click();a.remove();
   setTimeout(()=>URL.revokeObjectURL(href),60000);notify('downloaded',true)
 })
}
async function copy(value,source){
 try{await navigator.clipboard.writeText(value);notify('copied',true);return true}catch{
   const temp=el('textarea');temp.value=value;source.parentNode.append(temp);temp.select();
   let result=false;try{result=document.execCommand('copy')}catch{}temp.remove();
   notify(result?'copied':'copyManual',result);if(!result&&source.select)source.select();return result
 }
}
function openText(value){
 draft=value===undefined;
 $('editorTitle').textContent=t(draft?'sendText':'text');
 $('send').textContent=t(draft?'send':'copy');$('cancelText').textContent=t(draft?'cancel':'close');
 $('message').readOnly=!draft;$('message').value=value??'';
 $('editor').showModal();$('message').focus()
}
document.querySelectorAll('[data-icon]').forEach(n=>icon(n,n.dataset.icon));
$('lang').onchange=e=>{lang=e.target.value;try{localStorage.setItem('lang',lang)}catch{}render()};
$('rescan').onclick=rescan;$('ip').onchange=networkNote;$('startBtn').onclick=start;
$('collapse').onclick=()=>{$('sidebar').hidden=!$('sidebar').hidden;$('collapse').setAttribute('aria-expanded',String(!$('sidebar').hidden));render()};
$('pair').onsubmit=pair;$('stop').onclick=stop;
$('cancelStop').onclick=()=>$('confirm').close();
$('connectView').onclick=()=>{page=view?.connected?'connected':view?'wait':'start';render()};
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
}else invoke("stop").catch(()=>{}).finally(rescan);
render();setInterval(poll,1200);
