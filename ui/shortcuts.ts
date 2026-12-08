import definitions from './shortcuts.json' with {type:'json'};
export interface Binding {code:string;ctrl:boolean;alt:boolean;shift:boolean}
export type ShortcutPreferences=Record<string,Binding|null>;
export const shortcuts=definitions as {id:string;label:string;detail:string;scope:'window'|'global';default:Binding|null}[];
export const defaults=():ShortcutPreferences=>Object.fromEntries(shortcuts.map(d=>[d.id,d.default?{...d.default}:null]));
export const normalize=(saved?:ShortcutPreferences):ShortcutPreferences=>({...defaults(),...saved});
const names:Record<string,string>={Comma:',',Period:'.',Slash:'/',Backslash:'\\',Minus:'-',Equal:'=',BracketLeft:'[',BracketRight:']',ArrowLeft:'Left',ArrowRight:'Right',ArrowUp:'Up',ArrowDown:'Down',PageUp:'Page Up',PageDown:'Page Down'};
export const label=(binding:Binding|null|undefined)=>binding?[binding.ctrl?'Ctrl':'',binding.alt?'Alt':'',binding.shift?'Shift':'',names[binding.code]||binding.code.replace(/^(Key|Digit)/,'')].filter(Boolean).join(' + '):'Not assigned';
export const same=(a:Binding|null|undefined,b:Binding|null|undefined)=>!!a&&!!b&&a.code===b.code&&a.ctrl===b.ctrl&&a.alt===b.alt&&a.shift===b.shift;
export function fromEvent(e:Pick<KeyboardEvent,'code'|'ctrlKey'|'altKey'|'shiftKey'>):Binding{return {code:e.code,ctrl:e.ctrlKey,alt:e.altKey,shift:e.shiftKey}}
export function validation(binding:Binding,global=false):string|null{
 const code=binding.code;
 if(!/^(Key[A-Z]|Digit[0-9]|F([1-9]|10|11))$/.test(code)&&!['Enter','Space',...Object.keys(names),'Home','End','Insert','Delete'].includes(code))return 'Use a letter, number, F1–F11, or a supported navigation key. Esc and Tab keep their usual behavior.';
 if(!binding.ctrl&&!binding.alt&&!code.startsWith('F'))return 'Include Ctrl or Alt, or use an F1–F11 key.';
 if((binding.alt&&code==='F4')||(binding.ctrl&&binding.alt&&code==='Delete')||(binding.ctrl&&!binding.alt&&!binding.shift&&['KeyA','KeyC','KeyV','KeyX','KeyZ','KeyY'].includes(code)))return 'This combination is reserved for Windows or text editing.';
 if(global&&(!binding.ctrl||(!binding.alt&&!binding.shift)))return 'For the global shortcut, include Ctrl + Alt or Ctrl + Shift.';
 return null;
}
export function validateAll(prefs:ShortcutPreferences):string|null{
 for(const def of shortcuts){const b=prefs[def.id];if(!b)continue;const error=validation(b,def.scope==='global');if(error)return error;const duplicate=shortcuts.find(other=>other.id!==def.id&&same(b,prefs[other.id]));if(duplicate)return `This combination is already assigned to ${duplicate.label}.`;}
 return null;
}
export function match(e:KeyboardEvent,prefs:ShortcutPreferences):string|undefined{
 if(e.metaKey||e.isComposing||e.getModifierState('AltGraph'))return;
 return shortcuts.find(d=>d.scope==='window'&&same(prefs[d.id],fromEvent(e)))?.id;
}
