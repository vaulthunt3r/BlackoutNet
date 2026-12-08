import {useState} from 'react';
import {act,type State,native} from '../api';
import '../stability.css';

export default function StabilityTest({data,onRefresh}:{data:State|null;onRefresh:()=>Promise<void>}) {
 const [pending,setPending]=useState(''),[error,setError]=useState(''),[notice,setNotice]=useState('');
 const test=data?.stability;
 async function run(kind:string) {
  if(pending)return;
  setPending(kind);setError('');setNotice('');
  try {
   const result=await act({kind});
   if(kind==='stability_mark')setNotice('Disconnect time recorded. Reconnect or restart BlackoutNet if needed; this test will continue.');
   if(result.path)setNotice('Report saved. Open the test folder and share report.json.');
   await onRefresh();
  } catch(e) {setError(String(e));await onRefresh();}
  finally {setPending('');}
 }
 return <section className="panel stability-panel" aria-label="Stability test">
  <div className="section-heading"><h2>Stability test</h2><span className="stability-status">{test?.active?'[REC] Recording':test?'[SAVED] Test finished':'[READY]'}</span></div>
  <p>Record a battery test or adapter changes. Power, battery saver, network state and clients are saved on this laptop, including across app restarts.</p>
  {!test?.active&&<p className="muted">Start recording before unplugging power. Then use your phone normally. Recording does not start, stop or repair the network.</p>}
  {test&&<p className="muted small">Started {new Date(test.started).toLocaleString('en-GB')}. {test.active?'Minimize the app to keep the network running. Closing it stops the network; recording resumes when you reopen it.':'The saved test remains in its folder when you start another one.'}</p>}
  <div className="actions stability-actions">
   {!test?.active?<button className="button primary" disabled={!!pending||!native||!!data?.stability_error} onClick={()=>run('stability_start')}>Start stability test</button>:<>
    <button className="button" disabled={!!pending} onClick={()=>run('stability_mark')}>Phone disconnected</button>
    <button className="button primary" disabled={!!pending} onClick={()=>run('stability_finish')}>Finish &amp; save report</button>
   </>}
   {test&&<><button className="button" disabled={!!pending} onClick={()=>run('stability_export')}>{test.active?'Save report so far':'Save report again'}</button><button className="button" disabled={!!pending} onClick={()=>run('stability_folder')}>Open test folder</button></>}
  </div>
  {pending&&<p role="status">{pending==='stability_mark'?'Saving the disconnect time…':pending==='stability_folder'?'Opening the folder…':'Collecting diagnostics… Network monitoring continues. This can take up to 20 seconds.'}</p>}
  {notice&&<p role="status">{notice}</p>}
  {(error||data?.stability_error||test?.warning)&&<p role="alert">{error||data?.stability_error||test?.warning}</p>}
  {test?.report&&<p className="stability-path"><strong>Report</strong><br/>{test.report}</p>}
  {test?.active&&<p className="muted small">If the phone drops off, click Phone disconnected when possible. If the app exits unexpectedly, reopen it and finish this test. A missing ping reply alone is not recorded as a disconnect.</p>}
  <p className="muted small">Reports contain device names, local addresses and Windows diagnostics, but no Wi-Fi password. Up to 32 MiB of events per test; earlier tests are kept.</p>
 </section>;
}
