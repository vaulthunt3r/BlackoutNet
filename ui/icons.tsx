import {createContext,useContext} from 'react';
import * as L from 'lucide-react';
import type {LucideProps,LucideIcon} from 'lucide-react';
import brand from './assets/brand.json' with {type:'json'};

export const PixelIcons=createContext(false);
// Original 16-cell glyphs. Integer coordinates and filled edges keep the set square.
const glyphs={
 Radio:brand.rectangles.map(([x,y,w,h])=>`M${x} ${y}h${w}v${h}h${-w}z`).join(''),
 Wifi:'M2 2h12v2H2zM0 4h3v2H0zm13 0h3v2h-3zM4 6h8v2H4zM2 8h3v2H2zm9 0h3v2h-3zM6 10h4v2H6zm1 3h2v2H7z',
 WifiOff:'M2 2h12v2H2zM0 4h3v2H0zm13 0h3v2h-3zM5 7h2v2H5zm4 4h2v2H9zM2 0h2v3H2zm2 3h2v3H4zm2 3h2v3H6zm2 3h2v3H8zm2 3h2v3h-2z',
 ShieldCheck:'M2 1h12v9h-2v3h-2v2H6v-2H4v-3H2zM4 3v7h2v2h4v-2h2V3zM5 6h2v2h2V6h2V4H9v2H7v2H5z',
 ArrowDownLeft:'M2 3h2v8h8v2H2zM11 1h3v3h-3zM9 4h3v2H9zM7 6h3v2H7zM5 8h3v2H5z',
 ArrowUpRight:'M4 2h10v10h-2V4H4zM1 12h3v3H1zM3 10h3v2H3zM5 8h3v2H5zM7 6h3v2H7z',
 Square:'M2 2h12v12H2zM4 4v8h8V4z',
 Play:'M4 1h2v2h2v2h2v2h2v2h-2v2H8v2H6v2H4z',
 ChevronRight:'M5 2h2v2H5zM7 4h2v2H7zM9 6h2v4H9zM7 10h2v2H7zM5 12h2v2H5z',
 Usb:'M4 0h2v4h4V0h2v4h2v6h-2v2h-2v4H6v-4H4v-2H2V4h2z',
 Battery:'M1 4h12v2h2v4h-2v2H1zM3 6v4h8V6zM4 7h5v2H4z',
 PlugZap:'M4 0h2v4h4V0h2v4h2v6h-2v2h-2v4H6v-4H4v-2H2V4h2z',
 Clock:'M4 1h8v2h2v2h1v7h-2v2h-2v1H4v-2H2v-2H1V4h2V2h1zM4 4v8h8V4zM7 4h2v4h3v2H7z',
 LayoutDashboard:'M1 1h6v6H1zM9 1h6v6H9zM1 9h6v6H1zM9 9h6v6H9z',
 Settings:'M6 0h4v3h2V2h2v2h-1v2h3v4h-3v2h1v2h-2v-1h-2v3H6v-3H4v1H2v-2h1v-2H0V6h3V4H2V2h2v1h2zM5 5v6h6V5zM7 7h2v2H7z',
 ScrollText:'M2 1h9v2h3v12H2zM4 3v10h8V5H9V3zM5 6h5v1H5zm0 3h5v1H5zm0 2h3v1H5z',
 Zap:'M7 0h5v2h-2v3H8v1h5v2h-2v3H9v3H7v2H5v-6H2V8h2V5h1V2h2z',
 QrCode:'M0 0h7v7H0zM2 2v3h3V2zM9 0h7v7H9zM11 2v3h3V2zM0 9h7v7H0zM2 11v3h3v-3zM9 9h3v3H9zm4 0h3v2h-3zm-4 4h2v3H9zm3 1h2v2h-2zm2-2h2v2h-2z',
 Copy:'M5 1h9v11h-2V3H5zM1 5h9v10H1zM3 7v6h5V7z',
 Eye:'M4 3h8v2h2v2h2v2h-2v2h-2v2H4v-2H2V9H0V7h2V5h2zM4 5v6h8V5zM6 6h4v4H6z',
 EyeOff:'M1 1h2v2H1zm2 2h2v2H3zm2 2h2v2H5zm2 2h2v2H7zm2 2h2v2H9zm2 2h2v2h-2zm2 2h2v2h-2zM6 3h6v2h2v2h2v2h-2v2h-2V7h-2V5H6zM0 7h2V5h2v4h2v2h4v2H4v-2H2V9H0z',
 X:'M2 2h2v2H2zm2 2h2v2H4zm2 2h4v4H6zm4-2h2v2h-2zm2-2h2v2h-2zM4 10h2v2H4zm-2 2h2v2H2zm8-2h2v2h-2zm2 2h2v2h-2z',
 Check:'M1 7h2v2H1zm2 2h2v2H3zm2 2h2v2H5zm2-2h2v2H7zm2-2h2v2H9zm2-2h2v2h-2zm2-2h2v2h-2z',
 Download:'M7 1h2v8h2V7h2v2h-2v2H9v2H7v-2H5V9H3V7h2v2h2zM1 12h2v2h10v-2h2v4H1z',
 Activity:'M0 8h3V6h1V3h2v3h1v4h1v3h1V9h2V6h2v2h3v2h-5v2h-1v3H7v-2H6V9H5V7H4v3H0z',
 Smartphone:'M4 0h8v16H4zM6 2v10h4V2zM7 13v1h2v-1z',
 AlertTriangle:'M7 0h2v3h2v3h2v3h2v6H1V9h2V6h2V3h2zM7 5v4h2V5zm0 6v2h2v-2z',
 LoaderCircle:'M2 2h4v4H2zm8 0h4v4h-4zM2 10h4v4H2zm8 0h4v4h-4z',
 Pencil:'M11 0h3v2h2v3h-2v2h-2v2h-2v2H8v2H6v2H0v-6h2V7h2V5h2V3h2V1h3zM3 10v3h3v-2H5v-1z',
 PanelLeftClose:'M1 1h14v14H1zM3 3v10h2V3zm4 0v10h6V3zM10 5h2v2h-2zM8 7h2v2H8zm2 2h2v2h-2z',
 PanelLeftOpen:'M1 1h14v14H1zM3 3v10h2V3zm4 0v10h6V3zM8 5h2v2H8zm2 2h2v2h-2zM8 9h2v2H8z',
 Bell:'M6 0h4v2h2v2h1v6h2v2H1v-2h2V4h1V2h2zM5 4v6h6V4zM6 13h4v3H6z',
 Palette:'M3 1h10v2h2v8h-5v4H3v-2H1V3h2zM4 4v2h2V4zm5 0v2h2V4zM4 9v2h2V9z',
 Keyboard:'M0 3h16v10H0zM2 5v1h2V5zm4 0v1h2V5zm4 0v1h2V5zm4 0v1h1V5zM2 8v1h2V8zm4 0v1h2V8zm4 0v1h2V8zM3 10v1h10v-1z',
 AppWindow:'M1 1h14v14H1zM3 3v2h2V3zm4 0v2h2V3zm-4 4v6h10V7z',
 Monitor:'M0 1h16v11H9v2h4v2H3v-2h4v-2H0zM2 3v7h12V3z',
 Terminal:'M1 3h2v2H1zm2 2h2v2H3zm2 2h2v2H5zM3 9h2v2H3zm-2 2h2v2H1zm7 1h7v2H8z',
 Sparkles:'M7 1h2v4h2v2h4v2h-4v2H9v4H7v-4H5V9H1V7h4V5h2z',
 Info:'M2 1h12v2h2v10h-2v2H2v-2H0V3h2zM2 3v10h12V3zM7 4h2v2H7zm-1 4h3v3h1v1H6v-1h1V9H6z',
} satisfies Record<string,string>;
function icon(name:keyof typeof glyphs,Classic:LucideIcon){
 return function Icon({size=20,className='',strokeWidth:_,absoluteStrokeWidth:__,...props}:LucideProps){
  const pixel=useContext(PixelIcons);
  if(!pixel)return <Classic size={size} className={className} strokeWidth={_} absoluteStrokeWidth={__} {...props}/>;
  return <svg width={size} height={size} viewBox="0 0 16 16" fill="currentColor" stroke="none" shapeRendering="crispEdges" aria-hidden="true" className={`pixel-icon pixel-icon-${name} ${className}`} {...props}><path fillRule="evenodd" d={glyphs[name]}/></svg>;
 };
}
export const Keyboard=icon('Keyboard',L.Keyboard),Radio=icon('Radio',L.Radio),Wifi=icon('Wifi',L.Wifi),WifiOff=icon('WifiOff',L.WifiOff),ShieldCheck=icon('ShieldCheck',L.ShieldCheck),ArrowDownLeft=icon('ArrowDownLeft',L.ArrowDownLeft),ArrowUpRight=icon('ArrowUpRight',L.ArrowUpRight),Square=icon('Square',L.Square),Play=icon('Play',L.Play),ChevronRight=icon('ChevronRight',L.ChevronRight),Usb=icon('Usb',L.Usb),Battery=icon('Battery',L.Battery),PlugZap=icon('PlugZap',L.PlugZap),Clock=icon('Clock',L.Clock),LayoutDashboard=icon('LayoutDashboard',L.LayoutDashboard),Settings=icon('Settings',L.Settings),ScrollText=icon('ScrollText',L.ScrollText),Zap=icon('Zap',L.Zap),QrCode=icon('QrCode',L.QrCode),Copy=icon('Copy',L.Copy),Eye=icon('Eye',L.Eye),EyeOff=icon('EyeOff',L.EyeOff),X=icon('X',L.X),Check=icon('Check',L.Check),Download=icon('Download',L.Download),Activity=icon('Activity',L.Activity),Smartphone=icon('Smartphone',L.Smartphone),AlertTriangle=icon('AlertTriangle',L.AlertTriangle),LoaderCircle=icon('LoaderCircle',L.LoaderCircle),Pencil=icon('Pencil',L.Pencil),PanelLeftClose=icon('PanelLeftClose',L.PanelLeftClose),PanelLeftOpen=icon('PanelLeftOpen',L.PanelLeftOpen),Bell=icon('Bell',L.Bell),Palette=icon('Palette',L.Palette),AppWindow=icon('AppWindow',L.AppWindow),Monitor=icon('Monitor',L.Monitor),Terminal=icon('Terminal',L.Terminal),Sparkles=icon('Sparkles',L.Sparkles),Info=icon('Info',L.Info);
