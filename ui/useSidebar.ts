import {useEffect,useRef,useState} from 'react';
import {act} from './api';

// Layout reacts locally. Preference writes are serialized and rapid clicks coalesce.
export default function useSidebar(saved:boolean|undefined,onError:(error:string)=>void){
 const [collapsed,setCollapsed]=useState(saved??false);
 const initialized=useRef(false),desired=useRef(false),confirmed=useRef(false),writing=useRef(false),alive=useRef(true);
 useEffect(()=>{alive.current=true;return()=>{alive.current=false}},[]);
 useEffect(()=>{if(saved!==undefined&&!initialized.current){initialized.current=true;desired.current=saved;confirmed.current=saved;setCollapsed(saved)}},[saved]);
 const flush=async()=>{
  if(writing.current)return;
  writing.current=true;
  try{
   while(desired.current!==confirmed.current){
    const next=desired.current;
    await act({kind:'preferences',sidebar_collapsed:next});
    confirmed.current=next;
   }
  }catch(error){desired.current=confirmed.current;if(alive.current){setCollapsed(confirmed.current);onError(`Could not save sidebar preference: ${String(error)}`)}}
  finally{writing.current=false}
 };
 const toggle=()=>{if(!initialized.current)return;desired.current=!desired.current;setCollapsed(desired.current);void flush()};
 return {collapsed,toggle};
}
