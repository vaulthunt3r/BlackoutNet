import {useEffect,useState} from 'react';
import {unavailableAdapters,type UnavailableAdapter} from './api';

export default function useUnavailableAdapters(visible:boolean){
 const [devices,setDevices]=useState<UnavailableAdapter[]>([]),[error,setError]=useState('');
 useEffect(()=>{
  if(!visible)return;
  let alive=true,timer:ReturnType<typeof setTimeout>;
  const read=async()=>{
   try{const next=await unavailableAdapters();if(alive){setDevices(next);setError('')}}
   catch{if(alive){setDevices([]);setError('Could not check USB devices. The Wi-Fi adapter list is still available.')}}
   finally{if(alive)timer=setTimeout(read,5000)}
  };
  read();return()=>{alive=false;clearTimeout(timer)};
 },[visible]);
 return {devices,error};
}
