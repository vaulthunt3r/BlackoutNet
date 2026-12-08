import {useEffect,useState,type ReactNode} from 'react';
import {installationInfo,type InstallationInfo} from '../api';
import {Radio,Play,QrCode,Info,ScrollText,Settings,ChevronRight,Wifi,AppWindow} from '../icons';
import {APP_VERSION} from '../version';
import {normalize,label,shortcuts as shortcutDefinitions,type ShortcutPreferences} from '../shortcuts';
import '../help.css';

export type HelpDestination='overview'|'events'|'network'|'automation'|'notifications'|'window'|'keyboard';
type Props={onNavigate:(destination:HelpDestination)=>void;shortcuts?:ShortcutPreferences;networkAddress?:string|null};
const tabs=[{id:'start',label:'Start here',Icon:Play},{id:'questions',label:'Common questions',Icon:Info},{id:'about',label:'About',Icon:AppWindow}];

function Section({title,children}:{title:string;children:ReactNode}){
 return <section className="panel help-panel"><div className="section-heading"><h2>{title}</h2></div>{children}</section>;
}
function Question({title,children}:{title:string;children:ReactNode}){
 return <details className="help-question"><summary><ChevronRight size={14}/><span>{title}</span></summary><div className="help-answer">{children}</div></details>;
}

export default function Help({onNavigate,shortcuts,networkAddress}:Props){
 const bindings=normalize(shortcuts);
 const [tab,setTab]=useState('start');
 const [installation,setInstallation]=useState<InstallationInfo|null>(null);
 useEffect(()=>{let live=true;installationInfo().then(info=>{if(live)setInstallation(info)}).catch(()=>{});return()=>{live=false}},[]);
 const link=(destination:HelpDestination,label:string)=><button type="button" className="text-button help-link" onClick={()=>onNavigate(destination)}>{label}<ChevronRight size={14}/></button>;
 return <div className="help">
  <div className="settings-tabs help-tabs" role="tablist" aria-label="Help topics">
   {tabs.map(({id,label,Icon},index)=><button key={id} id={`help-tab-${id}`} type="button" role="tab" aria-selected={tab===id} aria-controls="help-content" tabIndex={tab===id?0:-1} onClick={()=>setTab(id)} onKeyDown={e=>{
    const next=e.key==='ArrowRight'?(index+1)%tabs.length:e.key==='ArrowLeft'?(index+tabs.length-1)%tabs.length:e.key==='Home'?0:e.key==='End'?tabs.length-1:null;
    if(next!==null){e.preventDefault();setTab(tabs[next].id);document.getElementById(`help-tab-${tabs[next].id}`)?.focus()}
   }}><Icon size={16}/>{label}</button>)}
  </div>
  <div id="help-content" role="tabpanel" aria-labelledby={`help-tab-${tab}`}>
   {tab==='start'&&<>
    <Section title="Wi-Fi when there is no internet to share">
     <p className="help-lead">Connect your devices even when the router is unavailable.</p>
     <p>Windows Mobile Hotspot is designed to share an existing internet connection. With no connection to share, it may refuse to start. BlackoutNet creates a local Wi-Fi network without needing a router or an internet source.</p>
     <p className="muted">If your router still works and your devices are already connected to it, losing internet usually does not stop that local network. You may not need BlackoutNet.</p>
    </Section>
    <Section title="Connect in three steps">
     <ol className="help-steps">
      <li><span className="help-step-number" aria-hidden="true">[01]</span><div><h3><Wifi size={16}/>Choose your Wi-Fi adapter</h3><p>Open Overview and select the hardware you want to use. You can change the network name and password in Settings → Network while the network is stopped.</p></div></li>
      <li><span className="help-step-number" aria-hidden="true">[02]</span><div><h3><Play size={16}/>Start the network</h3><p>Click Start network, allow Windows permissions if asked, and wait for Network running. Preparation progress is shown in the window.</p></div></li>
      <li><span className="help-step-number" aria-hidden="true">[03]</span><div><h3><QrCode size={16}/>Connect your phone or laptop</h3><p>Click Connect for the QR code and password. On the other device, use its normal Wi-Fi settings. If it warns about no internet, choose to stay connected.</p></div></li>
     </ol>
     <button type="button" className="button primary" onClick={()=>onNavigate('overview')}>Go to Overview<ChevronRight size={16}/></button>
    </Section>
    <Section title="What can I do after connecting?">
     <p>Use apps that support a local network: share files, join a LAN game, or open a service running on your computer. For a local service, use the computer address shown on Overview and the port provided by that service.</p>
     <p className="muted">BlackoutNet provides the network. File transfer, chat and games need their own apps or services. It does not provide or share internet access.</p>
    </Section>
    <Section title="Open Windows shared folders">
     <p>In MiXplorer, add a new network storage connection using SMB. Use the laptop address below, your Windows account name and password. A saved connection through your router may use a different address.</p>
     {networkAddress?<p className="help-data-path"><strong>SMB address on this network</strong><br/><code>smb://{networkAddress.split('/')[0]}</code></p>:<p className="muted">Start the network in Overview to see its SMB address here.</p>}
     <p>Choose one of the folders already shared in Windows. Use your Windows account password, not the Wi-Fi password or Windows Hello PIN. Finding the computer automatically is optional: connect by address even when network search is empty.</p>
     <p>If a local web app opens but SMB does not, check Windows File and Printer Sharing and the firewall for this network. BlackoutNet does not publish folders or change their access permissions. Events → Diagnostics includes network profiles, sharing services and SMB firewall rules.</p>
     {link('events','Open sharing diagnostics in Events')}
    </Section>
   </>}
   {tab==='questions'&&<Section title="Common questions">
    <Question title="Which keyboard shortcuts are available?">
     <p>These are your saved combinations. Window shortcuts work while BlackoutNet is focused. Start / stop network and the global window shortcut are off until you assign them.</p>
     <dl className="help-shortcut-list">{shortcutDefinitions.map(d=><div key={d.id}><dt>{d.label}</dt><dd><kbd>{label(bindings[d.id])}</kbd></dd></div>)}</dl>
     <p>Esc closes a dialog or the tray panel. Holding a shortcut does not repeat its action. Network actions wait until the current operation is complete and are ignored while editing a field.</p>
     {link('keyboard','Open keyboard settings')}
    </Question>
    <Question title="My phone says No internet. Is something wrong?">
     <p>This is expected: BlackoutNet creates a local network without internet sharing. Choose Stay connected or Use this network when your phone asks. Nearby devices can still use compatible local apps.</p>
     <p>If the phone switches to another Wi-Fi network, reconnect it to the name shown in BlackoutNet.</p>
    </Question>
    <Question title="Why is Connect unavailable? Do I need Android Wi-Fi Direct?">
     <p>Connect becomes available after this copy of BlackoutNet has started and controls the network. Start it from Overview, then wait for Network running.</p>
     <p>Use the phone's normal Wi-Fi list or scan the QR code. You do not need Android's Wi-Fi Direct menu or a BlackoutNet app on the phone.</p>
     {link('overview','Open Overview')}
    </Question>
    <Question title="The network is missing, or my device has no IP address.">
     <p>Check that Overview shows Network running and that you are joining the same network name. For an authentication error, check the current password under Connect and reconnect the device.</p>
     <p>Authentication and receiving an IP address are separate steps. If the address stays missing, check Events for the startup or connection error. A device listed in the app is not, by itself, proof that all local services are reachable.</p>
     {link('events','Open Events')}
    </Question>
    <Question title="Why can I not use my Wi-Fi adapter?">
     <p>Being able to connect to Wi-Fi does not guarantee that the Windows driver can create a hotspot. BlackoutNet selects Wi-Fi Direct for compatible modern adapters or Hosted Network for compatible older adapters.</p>
     <p>Unavailable hardware is shown with a reason in the adapter list. Some settings, including the channel and security mode, are controlled by Windows and the driver.</p>
     {link('network','Open network settings')}
    </Question>
    <Question title="Why does Windows ask for permissions or briefly disconnect Wi-Fi?">
     <p>Windows requires administrator permission for some network operations. With multiple adapters, automatic preparation may briefly reconnect Wi-Fi and interrupt a VPN so Windows can use the selected hardware. BlackoutNet shows the steps and restores the other adapters.</p>
     <p>You can turn off Prepare the selected adapter automatically in Network settings. If Windows chooses a different adapter, startup may then be unable to continue.</p>
     {link('network','Open network settings')}
    </Question>
    <Question title="Check connection reports no ICMP reply. Is my device disconnected?">
     <p>Not necessarily. Check connection sends a ping. Phones can ignore it or stop replying while asleep. A timeout alone does not prove that the Wi-Fi connection is broken. Try the local app or service you want to use.</p>
    </Question>
    <Question title="Does closing the window stop the network?">
     <p>Yes. The × button exits BlackoutNet and stops its network. To keep it running in the background, choose Hide in system tray under Settings → Window & startup, then minimize the window.</p>
     <p>The tray icon stays available while BlackoutNet is running. Keep on taskbar leaves the minimized window on the taskbar; Hide in system tray removes it from the taskbar. Both modes keep the network running.</p>
     <p>The tray icon opens quick controls. Its menu also includes Stop network and exit.</p>
     {link('window','Open window settings')}
    </Question>
    <Question title="Can the network start when power or internet is lost?">
     <p>Settings → Automation has separate rules for switching to battery and losing internet: Off, Ask to start, or Start automatically. Rules work while BlackoutNet is open or in the tray, and apply to the next event.</p>
     <p>A running network stays active. After a manual stop, the same event does not restart it. Launch with Windows starts the app; it does not by itself start the network.</p>
     {link('automation','Open automation settings')}
    </Question>
    <Question title="Why are there no notifications or sounds?">
     <p>Settings → Notifications controls start, stop, device and adapter events, plus sound. Network started and stopped messages follow the confirmed result, not the initial button press.</p>
     <p>Windows notification settings and Do not disturb can also affect display or sound. Use Test notification to check delivery.</p>
     <p>Network stopped also covers an unexpected access-point stop and loss of contact with the background engine. Client departures and unexpected stops require two successful state samples; a single query failure or missing ping reply is not a confirmed disconnect. Notifications cannot be sent after the whole app has exited.</p>
     {link('notifications','Open notification settings')}
    </Question>
    <Question title="How do I report a problem?">
     <p>Open Events and note the error. Diagnostics displays a Windows report; Export includes recent saved sessions, power changes and Windows network diagnostics, even after restarting the app. Include the approximate time and whether the laptop was on battery or asleep.</p>
     <p>Local diagnostic logs are saved automatically in the logs subfolder of the data folder shown under About. Their size and history are limited. Wi-Fi passwords are excluded.</p>
     <p>Review the report before sharing: it can contain device names, local addresses and other network details.</p>
     {link('events','Open Events')}
    </Question>
    <Question title="Why did the network stop on battery?">
     <p>Sleep, an adapter reset or a driver error can interrupt a hotspot. Keep the laptop awake while testing. Battery power alone does not mean the network should stop, and changing the app theme does not control the Wi-Fi adapter.</p>
     <p>Before testing, open Events → Start stability test, then unplug power and use the phone normally. If it disconnects, click Phone disconnected to mark the time. Recording does not change the network or power settings.</p>
     <p>After the test, click Finish &amp; save report, then Open test folder and share report.json. If BlackoutNet exits unexpectedly, reopen it: recording continues in the same test. Finish the test even if no disconnection happened. A lost ping reply alone is not treated as a disconnected client.</p>
     {link('events','Export diagnostics in Events')}
    </Question>
   </Section>}
   {tab==='about'&&<>
    <Section title="BlackoutNet">
     <div className="help-identity"><Radio size={32}/><div><strong>BlackoutNet {APP_VERSION}</strong><span>Local Wi-Fi without a router or internet source.</span></div></div>
     <p>Created for the moment when the router is unavailable and Windows Mobile Hotspot asks for an internet connection before it will start.</p>
    </Section>
    <Section title="Requirements and compatibility">
     <p>Windows 11 x64 is the tested platform. Windows 10 has not yet been verified. A Wi-Fi adapter with a compatible Windows driver is required; support varies by device and driver.</p>
     <p>The desktop interface requires Microsoft Edge WebView2 Runtime. The interface and this help are bundled with the app and work offline once the runtime is installed.</p>
    </Section>
    <Section title="Settings and reports">
     <p>{installation?.mode==='installed'?'This installed copy stores settings and exported reports in your Windows user profile. Updating or uninstalling the app keeps these files.':installation?.mode==='portable'?'This portable copy stores settings, reports and interface cache in the data folder beside BlackoutNet.exe. Keep that folder when updating.':'Installed copies keep data in your Windows user profile. Portable copies keep it in the data folder beside BlackoutNet.exe.'} Saved network passwords are protected with Windows account encryption and cannot be moved to another Windows account.</p>
     {installation&&<p className="help-data-path"><strong>Data folder</strong><br/>{installation.data_directory}</p>}
     <p>Setup offers Install for this user or Extract portable. The portable ZIP requires an installed WebView2 Runtime. Setup includes its offline installer; portable extraction places it in the prerequisites folder for use if needed.</p>
     <p className="muted">Help opens from the sidebar{bindings.help?` or with ${label(bindings.help)}`:''}. Reading it does not start, stop or change the network.</p>
     <div className="actions"><button type="button" className="button" onClick={()=>onNavigate('network')}><Settings size={16}/>Network settings</button><button type="button" className="button" onClick={()=>onNavigate('events')}><ScrollText size={16}/>Events</button></div>
    </Section>
   </>}
  </div>
 </div>;
}
