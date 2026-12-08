import {test,expect} from '@playwright/test';
import {nativeShortcuts} from './shortcut-fixture';

test('dashboard context menu is suppressed while text editing remains available',async({page})=>{
 await nativeShortcuts(page);
 await expect(page.locator('#page-heading')).toHaveText(/Keyboard test/i);
 const cancelled=await page.locator('#page-heading').evaluate(node=>!node.dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true})));
 expect(cancelled).toBe(true);
 await page.keyboard.press('Control+,');
 const field=page.getByRole('textbox',{name:'Network name',exact:true});
 await expect(field).toBeVisible();
 expect(await field.evaluate(node=>node.dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true})))).toBe(true);
 await field.fill('New network name');
 await expect(page.getByText('Unsaved changes — save before starting the network.')).toBeVisible();
});

test('sharing help uses the owned hotspot address, never a stale stopped address',async({page})=>{
 await nativeShortcuts(page);
 await page.evaluate(()=>{const w=window as any;Object.assign(w.__fixtureState.snapshot,{state:2,owned:true,ip:'192.168.137.1/24'});w.__refresh();});
 await page.keyboard.press('F1');
 await expect(page.getByText('smb://192.168.137.1',{exact:true})).toBeVisible();
 await expect(page.getByText(/A saved connection through your router may use a different address/)).toBeVisible();
 await page.evaluate(()=>{const w=window as any;w.__fixtureState.snapshot.state=1;w.__refresh();});
 await expect(page.getByText('smb://192.168.137.1',{exact:true})).toHaveCount(0);
 await expect(page.getByText('Start the network in Overview to see its SMB address here.')).toBeVisible();
});
