import type {CSSProperties} from 'react';
import {Check, Sparkles} from '../icons';
import type {State} from '../api';
import {themes, themeId} from '../themes';
import '../appearance.css';

export default function AppearanceSettings({config,busy,onChange}:{config:State['config']|undefined;busy:boolean;onChange:(values:Record<string,unknown>)=>void}) {
 const selected = themeId(config?.theme, config?.pixel_palette);
 return <>
  <h2>Appearance</h2>
  <p className="muted">Pixel icons, square controls and ASCII charts in every theme. Changes are saved immediately.</p>
  <label className="setting-row theme-setting"><span><strong>Theme</strong><small>Also applies to the tray panel.</small></span>
   <select aria-label="Theme" disabled={busy} value={selected} onChange={e=>onChange({theme:e.target.value})}>
    <option value="system">Follow Windows</option>
    {themes.map(t=><option value={t.id} key={t.id}>{t.name}</option>)}
   </select>
  </label>
  <div className="theme-gallery" role="group" aria-label="Color themes">
   {themes.map(t=><button key={t.id} className="theme-choice" data-sample-theme={t.id} aria-label={`Theme ${t.name}`} aria-pressed={selected===t.id} disabled={busy}
    style={{'--sample-bg':t.bg,'--sample-ink':t.text,'--sample-accent':t.accent,'--sample-tx':t.tx,'--sample-muted':t.muted} as CSSProperties}
    onClick={()=>onChange({theme:t.id})}>
    <span className="theme-choice-title"><strong>{t.name}</strong><span className="theme-check">{selected===t.id?<Check size={14}/>:<span aria-hidden="true">[ ]</span>}</span></span>
    <span className="theme-swatch" aria-hidden="true"><i/><i/><i/><span>▂▅▃▆▂</span></span>
   </button>)}
  </div>
  <label className="setting-row motion-setting"><Sparkles size={18} aria-hidden="true"/><span><strong>Reduce motion</strong><small>Keep the network indicator steady and reduce animations.</small></span><input type="checkbox" role="switch" checked={!!config?.reduced_motion} disabled={busy} onChange={e=>onChange({reduced_motion:e.target.checked})}/><span className="switch" aria-hidden="true"/></label>
 </>;
}
