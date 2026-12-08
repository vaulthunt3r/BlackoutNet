import type {State} from '../api';
import '../startup.css';
const markers={waiting:'·',active:'>',done:'✓',skipped:'–',failed:'!'};
const names={waiting:'Waiting',active:'In progress',done:'Done',skipped:'Not needed',failed:'Failed'};
export default function StartupProgress({progress}:{progress:State['startup']}){
 if(!progress)return null;
 const active=progress.steps.find(step=>step.status==='active');
 const status=progress.finished?(progress.error?'Startup failed':'Startup complete'):'Automatic startup';
 return <section className="startup-progress" aria-label="Startup progress">
  <header><strong>{status}</strong><span>{progress.finished?'Startup result':'BlackoutNet is handling the next steps'}</span></header>
  <ol>{progress.steps.map((step,index)=><li key={step.label} data-status={step.status} aria-current={step.status==='active'?'step':undefined}><span className="startup-marker" aria-hidden="true">{markers[step.status]}</span><span className="startup-step"><strong>{index+1}. {step.label}</strong><small>{names[step.status]}</small></span><p>{step.detail||'Waiting for the previous step.'}</p></li>)}</ol>
  <p className="startup-live" role="status" aria-live="polite">{active?.detail||(progress.error?'Startup stopped. The steps above show whether Wi-Fi was restored.':'Startup finished. Full details are available in Events.')}</p>
 </section>;
}
