import {useEffect} from 'react';

export default function useContextMenu(){
 useEffect(()=>{
  const handle=(event:MouseEvent)=>{
   const target=event.target instanceof Element?event.target:null;
   // Preserve native editing commands in fields. The dashboard itself has no
   // browser navigation, reload, save-page or inspection menu.
   if(!target?.closest('input, textarea, [contenteditable="true"]'))event.preventDefault();
  };
  document.addEventListener('contextmenu',handle);
  return()=>document.removeEventListener('contextmenu',handle);
 },[]);
}
