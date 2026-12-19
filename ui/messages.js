const messages={
 declineFile:['拒绝文件','Decline File'],
 preparingFile:['正在分块计算校验值…','Computing checksum in chunks…'],
 incomingFile:['收到文件请求','Incoming file'],
 receiveHelp:['选好位置后分块保存，校验完成前只保留临时文件。也可以仅暂存在内存中。','Choose where to save a verified file in chunks, or keep it in memory for this session.'],
 receiverFull:['接收方的暂存空间不足。请对方移除已保存的项目后再试。','The receiver has too little buffer space. Ask them to remove saved items and try again.'],
 bufferFull:['暂存空间不足。请选择保存位置，或先移除已接收的文件。','Not enough buffer space. Choose a destination or remove received files first.'],
 chooseSave:['选择保存位置…','Save As…'],holdFile:['仅暂存','Keep in Memory'],
 receivedOnDisk:['已保存到接收方设备','Saved on receiver'],
 awaitHost:['等待接收方选择保存方式…','Waiting for the receiver…'],
 declinedFile:['接收方已拒绝或取消文件。','The receiver declined or canceled the file.'],
 pausedUpload:['请继续上传或先放弃上次上传。','Resume or discard the previous upload first.'],
 receivingFile:['接收中 · {done} / {size}','Receiving · {done} of {size}'],
 cancelReceive:['取消接收这个文件？','Cancel this file?'],
 cancelReceiveNote:['将清除未完成的内容。其他文件不受影响。','The incomplete transfer will be discarded. Other files will be kept.'],
 cancelTransfer:['取消接收','Cancel transfer'],
 recent:['常用设备与记录','Devices & history'],remember:['记住设备地址与传输记录','Keep addresses and transfer history'],
 recordHint:['仅保存最近 50 条的时间、方向、设备 IP 和大小。地址可能变动，每次仍需配对。','Keep time, direction, IP and size for up to 50 shares. Addresses can change. Always pair again.'],
 erase:['清除记录','Clear history'],emptyRecent:['还没有记录','No history yet'],peers:['常用地址','Frequent addresses'],
 renew:['重新配对','Pair again'],rejoin:['请在本页输入新配对码，继续保存同一个文件。','Enter the new code on this page to resume saving the same file.'],
 renewHint:['立即撤销旧凭证，清空文字和收到的文件。新设备可下载全部已发送文件。请先核对共享内容。','Revoke the old token and clear text and received files. The new peer can access all outgoing files. Review them first.'],
 resume:['继续保存','Resume'],eraseHint:['清空本机设备和传输记录？已保存的文件不受影响。','Clear device and transfer history on this computer? Saved files are kept.'],
 space:['局域网','Local network'],connection:['设备连接','Connection'],transfers:['文件与文字','Transfers'],device:['对端设备','Other device'],
 language:['语言','Language'],auto:['跟随系统','Follow system'],hide:['隐藏侧栏','Hide sidebar'],show:['显示侧栏','Show sidebar'],
 stop:['断开连接','Disconnect'],close:['关闭','Close'],cancel:['取消','Cancel'],info:['详细信息','Details'],
 idle:['未连接','Not connected'],disabled:['未开启共享','Sharing is off'],waiting:['等待配对','Waiting to pair'],paired:['已连接','Connected'],
 welcome:['连接一台设备','Connect a device'],intro:['让电脑和手机接入同一个可信网络，开启后用浏览器配对。','Use the same trusted network on both devices, then pair in a browser.'],
 address:['本机网络地址','Local network address'],rescan:['刷新网络地址','Refresh network addresses'],
 local:['本机测试','Local test'],localNote:['仅本机浏览器可以连接。','Only browsers on this computer can connect.'],
 lanNote:['选择对方可以访问的本机 IPv4 地址。','Choose a local IPv4 address the other device can reach.'],
 start:['开启临时共享','Start sharing'],warning:['使用临时 HTTPS 证书。请在可信网络核对证书指纹和两端确认码。','Temporary HTTPS certificate. Use a trusted network and compare the certificate fingerprint and both pairing codes.'],
 tls:['无法创建临时证书，请重新开启共享。','Could not create a temporary certificate. Restart sharing.'],
 visible:['等待配对时允许附近的 LanBridge 发现我','Let nearby LanBridge apps find me while waiting'],
 discover:['查找附近设备','Find nearby devices'],searchAgain:['重新查找','Search again'],
 discoverNote:['选择对方显示的地址。发现结果未经验证，30 秒内有效。配对前请在浏览器中与对方核对完整证书指纹。','Choose the address shown on the other device. Results are unverified and expire in 30 seconds. Before pairing, compare the full certificate fingerprint in your browser with the host.'],
 pairInBrowser:['在浏览器中配对','Pair in browser'],
 openingPeer:['正在请求浏览器打开 {address}…','Opening {address} in your browser…'],
 openedPeer:['已请求浏览器打开 {address}。核对完整指纹后输入配对码。双方核对确认码并允许连接后，即可在浏览器中发送文件或文字。','Requested {address} in your browser. Verify the full fingerprint and enter the pairing code. Compare the confirmation code on both devices. After host approval, send files or text in the browser.'],
 peerExpired:['结果已过期或网络已变更，请重新查找。','These results expired or the network changed. Search again.'],
 openFailed:['无法打开浏览器。请复制地址到浏览器，或重新查找。','Couldn’t open a browser. Copy the address into your browser or search again.'],
 searching:['正在查找附近的共享…','Listening for nearby shares…'],
 noPeers:['未发现共享。请检查两端网卡和发现设置，或直接扫码。','No shares found. Check the networks and visibility settings or use the QR code.'],
 discoveryFailed:['无法使用局域网发现。请检查网卡与 UDP 46739 端口，或关闭发现并扫码。','Discovery unavailable. Check your network and UDP port 46739, or turn off discovery and use the QR code.'],
 fingerprint:['临时证书指纹 · SHA-256','Temporary certificate · SHA-256'],
 verifyCert:['请与浏览器证书详情逐字核对。无法核对或不一致时请断开。','Compare with the browser’s certificate details. Disconnect if unavailable or different.'],
 verify:['核对设备','Verify device'],approve:['一致，允许连接','Codes match · Allow'],reject:['拒绝并断开','Reject and stop'],
 guestCheck:['请在电脑上核对下方确认码，等待对方允许连接。','Compare this code on the computer and wait for approval.'],
 hostCheck:['来自 {ip} 的请求。请与对方屏幕核对下方确认码。','Request from {ip}. Compare this code with the other screen.'],
 paste:['粘贴剪贴板','Paste clipboard'],pasteFailed:['无法读取剪贴板，请手动粘贴。','Clipboard unavailable. Paste manually.'],
 retry:['继续上传','Resume upload'],discard:['放弃','Discard'],
 retryNote:['上传暂停，请在本次连接中继续。','Upload paused. Resume during this connection.'],

 scan:['扫描二维码加入','Scan to join'],guide:['也可以在另一台设备的浏览器中打开以下地址。','Or open this address in a browser on the other device.'],
 pin:['一次性配对码','One-time code'],pinHelp:['扫码会填入配对码。只允许一台设备连接，输错五次后关闭。','Scanning fills in the code. One device only. Five wrong attempts close the session.'],
 pair:['配对设备','Pair device'],codeHint:['输入电脑上显示的六位配对码。','Enter the six-digit code shown on the computer.'],
 connect:['连接','Connect'],copy:['复制','Copy'],copied:['已复制到剪贴板。','Copied to clipboard.'],copyManual:['请选中文本并手动复制。','Select the text and copy it manually.'],
 sendFile:['发送文件','Send file'],sendText:['发送文字','Send text'],send:['发送','Send'],read:['读取失败，请检查文件。','Unable to read the file.'],
 readText:['查看文字','View text'],text:['文字','Text'],save:['保存','Save'],saved:['文件已保存。','File saved.'],downloaded:['校验通过，已请求浏览器保存。','Verified. Download requested.'],
 remove:['移除','Remove'],removed:['该内容已从会话中移除。','This item is no longer available.'],
 limit:['单个文件最多 64 MiB，文字最多 32 KiB。','Up to 64 MiB per file or 32 KiB per text.'],
 inbox:['收到','Received'],outbox:['已发送','Sent'],noReceived:['尚未收到内容','Nothing received yet'],noSent:['尚未发送内容','Nothing shared yet'],
 receiveHint:['对方发来的文件与文字会显示在这里。','Files and text from your peer will appear here.'],
 sentHint:['选择文件或手动粘贴一段文字。','Choose a file or paste text to share.'],
 temporary:['30 分钟后自动断开。未保存的内容会清空，请及时保存。','Disconnects after 30 minutes. Save what you need before the session ends.'],
 sent:['已发送。','Sent.'],
 hashLabel:['SHA-256 校验值','SHA-256 checksum'],hash:['校验失败，已阻止保存。','Checksum mismatch. Save blocked.'],
 disconnected:['连接已结束，请在电脑上重新开启共享。','Session ended. Start a new one on the computer.'],
 lost:['暂时无法连接，正在重试。','Connection interrupted. Retrying.'],wrongPin:['配对码错误，请重新输入。','Incorrect code. Try again.'],
 locked:['错误次数过多，请重新开启共享。','Too many attempts. Start a new session.'],occupied:['已有设备连接。','Another device is already paired.'],
 blocked:['请使用电脑上显示的地址并连接相同子网。','Use the displayed address and connect to the same subnet.'],
 exit:['断开并清空本次会话？','Disconnect and clear the session?'],
 wipe:['未保存的文件和文字将丢失。已保存到设备的副本不会被删除。','Unsaved items will be lost. Saved copies on either device are unaffected.'],
 forget:['从会话移除这项内容？','Remove this item?'],forgetNote:['对方将无法再从这里获取它，已保存的副本仍然保留。','The item will no longer be available here. Saved copies remain on either device.'],
 noNetwork:['找不到所选地址，请刷新网络列表。','Address not found. Refresh the network list.'],
 bind:['无法开启共享，请检查网络地址。','Cannot start sharing. Check the network address.'],
 write:['保存失败，请检查磁盘和权限。','Save failed. Check storage and permissions.'],exists:['文件已存在，请换一个文件名。','File exists. Choose a different name.'],
 size:['超过大小限制，请选择较小的文件或缩短文字。','Size limit exceeded. Choose a smaller file or shorten the text.'],
 invalid:['内容无效或为空。','Invalid or empty content.'],filename:['文件名不受支持，请先重命名。','Unsupported filename. Rename the file first.'],
 full:['会话已满。请在电脑上移除部分内容后再试。','Session full. Remove items on the host and try again.'],
 busy:['另一个文件正在传输。','A transfer is in progress.'],timeout:['传输超时，请重试。','Transfer timed out. Retry.'],
 failed:['操作未完成，请检查连接后重试。','Could not complete the action. Check the connection and retry.'],
 aborted:['已取消传输。','Transfer cancelled.'],checking:['正在核对文件…','Verifying file…'],processing:['处理中…','Working…'],
 memory:['共用 {used} / 128 MiB','{used} / 128 MiB used'],connectedTo:['已连接到 {address}。','Connected to {address}.'],
 waitingHint:['配对时限','Pairing expires in'],remaining:['会话剩余','Time left'],selectFile:['选择要发送的文件','Select a file to send'],
 diskFull:['磁盘空间或配额不足。请腾出空间或改用其他磁盘。','Out of disk space or quota. Free up space or choose another disk.'],
 writeDenied:['无法写入该位置。请选择有写入权限的文件夹。','Access denied. Choose a writable folder.'],
 receiveAgain:['{reason} 请让对方重试，再选择保存位置。','{reason} Ask the sender to retry, then choose a destination again.'],
 remoteFull:['接收端磁盘空间不足。请等对方腾出空间或准备好其他位置，再重试。','The receiving disk is full. Retry when the host has space or another destination.'],
 remoteWrite:['接收端无法保存。请等对方准备好可写位置和新文件名后重试。','The host couldn’t save this file. Retry when the host has a writable folder and a new file name.'],
 settings:['设置…','Settings…'],settingsTitle:['LanBridge 设置','LanBridge Settings'],general:['通用','General'],
 zh:['简体中文','简体中文'],en:['English','English'],
 historySave:['本次传输记录未保存。请检查本地存储权限和剩余空间。','Couldn’t save transfer history. Check storage access and available space.'],
 prefsRead:['无法读取本地偏好。请检查存储权限后重新打开设置。','Can’t read preferences. Check local storage access and reopen Settings.'],
 prefsSave:['无法保存，已保留原设置。请检查本地存储权限和剩余空间后重试。','Couldn’t save. Previous settings retained. Check storage access and free space, then retry.'],
 tabOnly:['未能保存语言选择。请检查浏览器存储权限，本次选择仅用于当前页面。','Language applies to this page only. Check browser storage permissions to save your choice.'],
 updates:['版本与更新','Version & updates'],current:['当前版本','Current version'],latest:['最新稳定版','Latest stable release'],
 check:['检查更新','Check for updates'],download:['下载并校验','Download & verify'],rollback:['回退上版','Restore previous'],
 checkingRelease:['正在访问 GitHub…','Contacting GitHub…'],upToDate:['已是最新版本','Up to date'],
 updateError:['无法检查或启动更新。请检查网络或访问发布页。','Unable to check or start the update. Check your connection or visit Releases.'],
 onRequest:['仅在你请求检查或下载时连接 GitHub。完整安装包见发布页。','GitHub is contacted only when you check or download. Full packages are on the Releases page.'],
 portable:['Windows 便携版只更换主程序。请先完成传输，在新窗口核对路径，退出本程序后输入 YES 确认。其他依赖变化请下载完整包。','The Windows portable updater replaces only the executable. Finish transfers, check the path in the new window, quit the app and type YES. Use the full package for dependency changes.'],
 confirmUpdate:['继续打开版本管理窗口？','Open the version manager?'],started:['请在版本管理窗口继续。','Continue in the version manager window.']
};

// Keep the existing storage keys. Guests only use the language preference.
let lang='auto',remember=false,prefsError='';
function readPreferences(desktop){
 try{
  const saved=localStorage.getItem('lang');
  lang=['zh','en'].includes(saved)?saved:'auto';
  remember=desktop&&localStorage.getItem('remember')==='true';
  prefsError='';
 }catch{
  remember=false;
  prefsError='prefsRead';
 }
}
function savePreference(key,value){
 try{
  localStorage.setItem(key,String(value));
  if(key==='lang')lang=value;
  if(key==='remember')remember=value;
  prefsError='';
 }catch{prefsError='prefsSave'}
}
const zh=()=>lang==='zh'||(lang==='auto'&&/^zh/i.test(navigator.language));
const t=(key,args={})=>(messages[key]?.[zh()?0:1]||key).replace(/\{(\w+)\}/g,(_,k)=>String(args[k]??''));
