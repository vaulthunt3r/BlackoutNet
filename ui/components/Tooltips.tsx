import {useEffect,useId,useLayoutEffect,useRef,useState} from 'react';
import {createPortal} from 'react-dom';
import '../tooltips.css';

type Hint={element:Element;text:string};
const selector='[data-tooltip], .icon-button[aria-label]';

export default function Tooltips({visible}:{visible:boolean}) {
 const id=useId(),box=useRef<HTMLDivElement>(null);
 const [hint,setHint]=useState<Hint|null>(null),[position,setPosition]=useState({left:8,top:8});
 useEffect(()=>{
  if(!visible){setHint(null);return;}
  let active:Element|null=null,showTimer:ReturnType<typeof setTimeout>|undefined,hideTimer:ReturnType<typeof setTimeout>|undefined;
  const clearTimers=()=>{clearTimeout(showTimer);clearTimeout(hideTimer)};
  const hide=()=>{clearTimers();active=null;setHint(null)};
  const reveal=(element:Element,delay:number)=>{
   if(element===active){clearTimeout(hideTimer);return;}
   clearTimers();
   active=element;setHint(null);
   const show=()=>{
    if(!element.isConnected){hide();return;}
    const text=element.getAttribute('data-tooltip')||element.getAttribute('aria-label');
    if(text)setHint({element,text});
   };
   if(delay)showTimer=setTimeout(show,delay);else show();
  };
  const over=(event:PointerEvent)=>{
   if(event.pointerType==='touch')return;
   const target=event.target instanceof Element?event.target:null;
   if(target?.closest('.pixel-tooltip')){clearTimeout(hideTimer);return;}
   const element=target?.closest(selector);
   if(element)reveal(element,350);
  };
  const out=(event:PointerEvent)=>{
   const from=event.target instanceof Element?event.target:null;
   if(!from||(!active?.contains(from)&&!from.closest('.pixel-tooltip')))return;
   const next=event.relatedTarget instanceof Element?event.relatedTarget:null;
   if(next&&(active?.contains(next)||next.closest('.pixel-tooltip')))return;
   hideTimer=setTimeout(hide,120);
  };
  const focus=(event:FocusEvent)=>{
   const element=event.target instanceof Element?event.target.closest(selector):null;
   if(element?.matches(':focus-visible'))reveal(element,0);
  };
  const key=(event:KeyboardEvent)=>{if(event.key==='Escape')hide()};
  const visibility=()=>{if(document.hidden)hide()};
  document.addEventListener('pointerover',over);document.addEventListener('pointerout',out);
  document.addEventListener('focusin',focus);document.addEventListener('focusout',hide);
  document.addEventListener('pointerdown',hide);document.addEventListener('click',hide);
  document.addEventListener('keydown',key);document.addEventListener('scroll',hide,true);
  document.addEventListener('visibilitychange',visibility);window.addEventListener('blur',hide);window.addEventListener('resize',hide);
  return()=>{
   clearTimers();document.removeEventListener('pointerover',over);document.removeEventListener('pointerout',out);
   document.removeEventListener('focusin',focus);document.removeEventListener('focusout',hide);
   document.removeEventListener('pointerdown',hide);document.removeEventListener('click',hide);
   document.removeEventListener('keydown',key);document.removeEventListener('scroll',hide,true);
   document.removeEventListener('visibilitychange',visibility);window.removeEventListener('blur',hide);window.removeEventListener('resize',hide);
  };
 },[visible]);
 useLayoutEffect(()=>{
  if(!hint||!box.current)return;
  const element=hint.element;
  const described=element.getAttribute('aria-describedby')?.split(/\s+/).filter(Boolean)||[];
  element.setAttribute('aria-describedby',[...described,id].join(' '));
  const place=()=>{
   const target=element.getBoundingClientRect(),size=box.current!.getBoundingClientRect();
   if(element.closest('.sidebar')&&target.right+size.width+16<=innerWidth){
    setPosition({left:target.right+8,top:Math.max(8,Math.min(innerHeight-size.height-8,target.top+(target.height-size.height)/2))});return;
   }
   const left=Math.max(8,Math.min(innerWidth-size.width-8,target.left+(target.width-size.width)/2));
   const above=target.height>48&&target.top-size.height-8>=8;
   const top=!above&&target.bottom+8+size.height<=innerHeight-8?target.bottom+8:Math.max(8,target.top-size.height-8);
   setPosition({left,top});
  };
  place();const observer=new ResizeObserver(place);observer.observe(box.current);
  return()=>{
   observer.disconnect();
   const remaining=(element.getAttribute('aria-describedby')||'').split(/\s+/).filter(value=>value&&value!==id);
   if(remaining.length)element.setAttribute('aria-describedby',remaining.join(' '));else element.removeAttribute('aria-describedby');
  };
 },[hint,id]);
 if(!hint)return null;
 // Dialogs occupy the browser's top layer. Keep their hints inside that layer.
 const container=hint.element.closest('dialog[open]')||document.body;
 return createPortal(<div ref={box} id={id} role="tooltip" className="pixel-tooltip" style={position}>{hint.text}</div>,container);
}
