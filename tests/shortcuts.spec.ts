import {test,expect,type Page} from '@playwright/test';
import {defaults,match,validation,validateAll} from '../ui/shortcuts';
import {nativeShortcuts} from './shortcut-fixture';
async function keyboardSettings(page:Page){await page.keyboard.press('Control+,');await page.getByRole('tab',{name:'Keyboard shortcuts',exact:true}).click()}
async function assign(page:Page,action:string,keys:string){await page.getByRole('button',{name:`Set shortcut for ${action}`,exact:true}).click();await page.keyboard.press(keys)}
async function save(page:Page){await page.getByRole('button',{name:'Save keyboard shortcuts',exact:true}).click();await expect(page.getByText('All changes saved',{exact:true})).toBeVisible()}

test('shortcut validation preserves editing keys, rejects conflicts and uses physical letter positions',()=>{
 const prefs=defaults();expect(prefs.toggle_network).toBeNull();expect(prefs.toggle_window).toBeNull();expect(validateAll(prefs)).toBeNull();
 expect(validation({code:'KeyC',ctrl:true,alt:false,shift:false})).toContain('reserved');
 expect(validation({code:'KeyB',ctrl:true,alt:true,shift:false},true)).toBeNull();
 expect(validation({code:'F12',ctrl:true,alt:true,shift:false},true)).not.toBeNull();
 const event={key:'и',code:'KeyB',ctrlKey:true,altKey:false,shiftKey:false,metaKey:false,isComposing:false,getModifierState:()=>false} as unknown as KeyboardEvent;
 expect(match(event,prefs)).toBe('sidebar');expect(match({...event,isComposing:true} as KeyboardEvent,prefs)).toBeUndefined();
 prefs.toggle_network=prefs.overview;expect(validateAll(prefs)).toContain('already assigned');
});

test('default shortcuts navigate, focus the adapter and open connection details without changing power',async({page})=>{
 await page.goto('/?demo=1');await expect(page.getByRole('button',{name:'Stop network',exact:true})).toBeEnabled();
 await page.keyboard.press('Control+Enter');await expect(page.getByRole('button',{name:'Stop network',exact:true})).toBeEnabled();
 await page.keyboard.press('Control+2');await expect(page.getByRole('heading',{name:'Devices',exact:true})).toBeVisible();
 await page.keyboard.press('Control+3');await expect(page.getByRole('heading',{name:'Events',exact:true})).toBeVisible();
 await page.evaluate(()=>window.dispatchEvent(new KeyboardEvent('keydown',{key:'и',code:'KeyB',ctrlKey:true,bubbles:true})));await expect(page.locator('.app')).toHaveClass(/sidebar-collapsed/);
 await page.keyboard.press('Control+b');await expect(page.locator('.app')).not.toHaveClass(/sidebar-collapsed/);
 await page.keyboard.press('Control+1');await page.keyboard.press('Control+Shift+c');await expect(page.getByRole('dialog',{name:'Connect a device'})).toBeVisible();
 await page.keyboard.press('Control+2');await expect(page.getByRole('dialog')).toBeVisible();await expect(page.getByRole('heading',{name:'Devices',exact:true})).toHaveCount(0);
 await page.keyboard.press('Escape');await expect(page.getByRole('dialog')).toHaveCount(0);
 await page.keyboard.press('Control+Shift+a');await expect(page.getByText('Stop the network to switch adapters.',{exact:true}).first()).toBeVisible();
 await page.getByRole('button',{name:'Stop network',exact:true}).click();await page.keyboard.press('Control+3');await page.keyboard.press('Control+Shift+a');await expect(page.getByRole('combobox',{name:'Wi-Fi adapter',exact:true})).toBeFocused();
 await page.keyboard.press('Control+Shift+c');await expect(page.getByRole('dialog')).toHaveCount(0);
 await page.keyboard.press('F1');await expect(page.getByRole('heading',{name:'Help',exact:true})).toBeVisible();
});

test('opt-in network shortcut ignores key repeat, field editing and dialogs; Ctrl S saves only current form',async({page})=>{
 await page.goto('/?demo=1');await expect(page.getByRole('button',{name:'Stop network',exact:true})).toBeEnabled();await keyboardSettings(page);
 await assign(page,'Start / stop network','Control+Enter');await expect(page.locator('.footer-mode')).toContainText('Network running');
 await page.keyboard.press('Control+s');await expect(page.getByText('All changes saved',{exact:true})).toBeVisible();
 await page.keyboard.press('Control+1');await page.keyboard.press('Control+Enter');await expect(page.getByRole('button',{name:'Start network',exact:true})).toBeEnabled();
 await page.keyboard.down('Control');await page.keyboard.down('Enter');await expect(page.getByRole('button',{name:'Stop network',exact:true})).toBeEnabled();
 await page.keyboard.down('Enter');await expect(page.getByRole('button',{name:'Stop network',exact:true})).toBeEnabled();await page.keyboard.up('Enter');await page.keyboard.up('Control');
 await page.keyboard.press('Control+Shift+c');await page.keyboard.press('Control+Enter');await expect(page.getByRole('dialog')).toBeVisible();await page.keyboard.press('Escape');await expect(page.getByRole('button',{name:'Stop network',exact:true})).toBeEnabled();
 await page.keyboard.press('Control+Enter');await expect(page.getByRole('button',{name:'Start network',exact:true})).toBeEnabled();
 await page.keyboard.press('Control+,');await page.getByRole('tab',{name:'Network',exact:true}).click();await page.getByLabel('Network name',{exact:true}).fill('Keyboard LAN');await page.keyboard.press('Control+Enter');await expect(page.locator('.footer-mode')).toContainText('Network stopped');
 await page.keyboard.press('Control+s');await expect(page.getByText('Network settings saved',{exact:true})).toBeVisible();await page.keyboard.press('Control+1');await expect(page.locator('h1')).toContainText('Keyboard LAN');
});

test('recording supports cancel, rejects duplicates and reserved keys, disables and restores bindings',async({page})=>{
 await page.goto('/?demo=1');await expect(page.getByRole('button',{name:'Stop network',exact:true})).toBeEnabled();await keyboardSettings(page);
 await assign(page,'Help','Control+1');await expect(page.getByRole('alert')).toContainText('already assigned');await page.keyboard.press('Escape');
 await expect(page.getByRole('button',{name:'Set shortcut for Help',exact:true})).toContainText('F1');
 await assign(page,'Help','Control+c');await expect(page.getByRole('alert')).toContainText('reserved');await page.keyboard.press('Escape');
 await assign(page,'Help','Control+Shift+h');await assign(page,'Overview','Control+Shift+o');
 await page.getByRole('button',{name:'Disable shortcut for Devices',exact:true}).click();await save(page);
 await page.keyboard.press('Control+2');await expect(page.getByRole('heading',{name:'Settings',exact:true})).toBeVisible();
 await page.keyboard.press('Control+1');await expect(page.getByRole('heading',{name:'Settings',exact:true})).toBeVisible();
 await page.keyboard.press('Control+Shift+h');await expect(page.getByRole('heading',{name:'Help',exact:true})).toBeVisible();await expect(page.locator('.help-shortcut')).toContainText('Ctrl + Shift + H');
 await page.getByRole('tab',{name:'Common questions',exact:true}).click();await page.getByText('Which keyboard shortcuts are available?',{exact:true}).click();await expect(page.locator('.help-shortcut-list')).toContainText('Ctrl + Shift + O');
 await page.getByRole('button',{name:'Open keyboard settings',exact:true}).click();await page.getByRole('button',{name:'Restore defaults',exact:true}).click();await save(page);
 await page.keyboard.press('Control+2');await expect(page.getByRole('heading',{name:'Devices',exact:true})).toBeVisible();
 await page.keyboard.press('F1');await expect(page.getByRole('heading',{name:'Help',exact:true})).toBeVisible();
});

test('keyboard settings fit pixel layouts and optional global binding remains distinct from local actions',async({page})=>{
 await page.goto('/?demo=1');await expect(page.getByRole('button',{name:'Stop network',exact:true})).toBeEnabled();await keyboardSettings(page);
 await assign(page,'Show / hide BlackoutNet','F2');await expect(page.getByRole('alert')).toContainText('include Ctrl + Alt or Ctrl + Shift');await page.keyboard.press('Escape');
 await assign(page,'Show / hide BlackoutNet','Control+Alt+b');await save(page);
 for(const width of [1160,760,360]){
  await page.setViewportSize({width,height:780});expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1)).toBe(true);
  expect(await page.locator('main').evaluate(el=>el.scrollWidth<=el.clientWidth+1)).toBe(true);
  await expect(page.getByRole('button',{name:'Set shortcut for Show / hide BlackoutNet',exact:true})).toContainText('Ctrl + Alt + B');
 }
 await page.setViewportSize({width:1160,height:780});await page.getByRole('tab',{name:'Appearance',exact:true}).click();await page.getByRole('combobox',{name:'Theme',exact:true}).selectOption('hacker');await page.getByRole('tab',{name:'Keyboard shortcuts',exact:true}).click();await page.evaluate(()=>document.fonts.ready);await page.screenshot({path:'checks/release-0417/keyboard.png'});
});

test('tray panel can open main navigation using the same window shortcuts',async({page})=>{
 await page.goto('/?demo=1&panel=quick');await expect(page.getByRole('button',{name:'Stop network',exact:true})).toBeEnabled();await page.keyboard.press('Control+2');await expect(page.getByRole('heading',{name:'Devices',exact:true})).toBeVisible();await expect(page.locator('.quick')).toHaveCount(0);
});

test('native state guards and immediate action latch prevent repeated network requests',async({page})=>{
 await nativeShortcuts(page);await expect(page.getByRole('button',{name:'Start network',exact:true})).toBeEnabled();
 await page.evaluate(()=>{const w=window as any;w.__fixtureState.busy=true;w.__refresh()});await expect(page.locator('[data-network-power]')).toBeDisabled();await page.keyboard.press('Control+Enter');
 await page.evaluate(()=>{const w=window as any;w.__fixtureState.busy=false;w.__fixtureState.guard='Adapter unavailable';w.__refresh()});await expect(page.locator('[data-network-power]')).toBeDisabled();await page.keyboard.press('Control+Enter');expect(await page.evaluate(()=>(window as any).__commands)).toEqual([]);
 await page.evaluate(()=>{const w=window as any;w.__fixtureState.guard=null;w.__refresh()});await expect(page.getByRole('button',{name:'Start network',exact:true})).toBeEnabled();
 await page.evaluate(()=>{for(let i=0;i<3;i++)window.dispatchEvent(new KeyboardEvent('keydown',{code:'Enter',key:'Enter',ctrlKey:true,bubbles:true}))});
 await expect(page.locator('[data-network-power]')).toBeDisabled();expect(await page.evaluate(()=>(window as any).__commands.filter((c:any)=>c.kind==='start').length)).toBe(1);
 await page.keyboard.press('Control+Enter');expect(await page.evaluate(()=>(window as any).__commands.length)).toBe(1);await page.evaluate(()=>(window as any).__finish());await expect(page.getByRole('button',{name:'Stop network',exact:true})).toBeEnabled();
});

test('the active global key is recorded instead of hiding the app; failed registration keeps saved preferences',async({page})=>{
 await nativeShortcuts(page);await expect(page.getByRole('button',{name:'Start network',exact:true})).toBeEnabled();await keyboardSettings(page);
 await page.getByRole('button',{name:'Set shortcut for Help',exact:true}).click();await expect.poll(()=>page.evaluate(()=>(window as any).__recording)).toBe(true);
 await page.evaluate(()=>(window as any).__registeredKey());await expect(page.getByRole('alert')).toContainText('already assigned to Show / hide BlackoutNet');expect(await page.evaluate(()=>(window as any).__commands)).toEqual([]);await page.keyboard.press('Escape');
 await page.getByRole('button',{name:'Set shortcut for Show / hide BlackoutNet',exact:true}).click();await expect.poll(()=>page.evaluate(()=>(window as any).__recording)).toBe(true);await page.evaluate(()=>(window as any).__registeredKey());await expect(page.getByRole('button',{name:'Set shortcut for Show / hide BlackoutNet',exact:true})).toContainText('Ctrl + Alt + B');await expect.poll(()=>page.evaluate(()=>(window as any).__recording)).toBe(false);
 await assign(page,'Show / hide BlackoutNet','Control+Alt+k');await page.evaluate(()=>(window as any).__failShortcutSave=true);await page.getByRole('button',{name:'Save keyboard shortcuts',exact:true}).click();await expect(page.getByRole('alert')).toContainText('already used by another app');expect(await page.evaluate(()=>(window as any).__fixtureState.config.shortcuts.toggle_window.code)).toBe('KeyB');
 await save(page);expect(await page.evaluate(()=>(window as any).__fixtureState.config.shortcuts.toggle_window.code)).toBe('KeyK');await expect(page.getByText('Global shortcut active:',{exact:false})).toContainText('Ctrl + Alt + K');
});
