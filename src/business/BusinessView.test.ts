import { afterEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'
import { createRouter, createMemoryHistory } from 'vue-router'
import BusinessView from '../views/BusinessView.vue'
import { setLocale } from '../localization'
import { canAccess } from '../auth/permissions'
import { businessRequest } from './transport'
import type { ProductDetail } from './transport'

vi.mock('./transport', async (importOriginal)=>{
  const actual = await importOriginal<typeof import('./transport')>()
  return {...actual,businessRequest:vi.fn()}
})
const dispatch=vi.mocked(businessRequest)
const item:ProductDetail={variantId:'tea',name:'Tea',unit:'cup',priceMinor:1000,manualCostMinor:300,extraCostMinor:0,autoDeduct:false,ingredients:[]}
const inventory=[{id:'mat',name:'Tea bags',discrete:true,stockMicros:100000000,valueMinor:15000,packs:[{id:'mat',name:'bag',parentId:null,parentCount:1,baseFactor:1},{id:'box',name:'box',parentId:'mat',parentCount:100,baseFactor:100}]}]
let cleanup:(()=>void)|undefined
afterEach(()=>{cleanup?.();cleanup=undefined;dispatch.mockReset();setLocale('ar')})
async function settle(){await new Promise(resolve=>setTimeout(resolve,0));await nextTick()}
async function mount(path:string,title:'products'|'pos'|'purchases',allow:(p?:string)=>boolean=()=>true){
  const router=createRouter({history:createMemoryHistory(),routes:[{path,component:BusinessView,meta:{title}}]})
  const root=document.createElement('div');document.body.append(root)
  const app=createApp(BusinessView).use(router).provide(canAccess,allow)
  await router.push(path);await router.isReady();app.mount(root);await settle()
  cleanup=()=>{app.unmount();root.remove()}
  return root
}
function button(root:HTMLElement,name:string){const e=[...root.querySelectorAll('button')].find(b=>b.textContent?.trim()===name);if(!e)throw Error('Missing button '+name);return e}
function field(root:HTMLElement,name:string){const e=[...root.querySelectorAll('label')].find(l=>l.firstChild?.textContent?.trim()===name)?.querySelector('input,select');if(!e)throw Error('Missing field '+name);return e as HTMLInputElement|HTMLSelectElement}
function input(e:HTMLInputElement|HTMLSelectElement,value:string){e.value=value;e.dispatchEvent(new Event(e.tagName==='SELECT'?'change':'input',{bubbles:true}))}
describe('business views',()=>{
  it('defaults existing products to manual and enables automatic deduction explicitly without duplicating estimated cost',async()=>{
    setLocale('en')
    dispatch.mockImplementation(async a=>{
      if(a.type==='product_details')return {kind:'product_details',data:[item]}
      if(a.type==='inventory')return {kind:'inventory',data:inventory}
      return {kind:'saved',data:'tea'}
    })
    const root=await mount('/products','products')
    button(root,'Edit').click();await settle()
    const checkbox=root.querySelector<HTMLInputElement>('input[type=checkbox]')!
    expect(checkbox.checked).toBe(false)
    expect((field(root,'Estimated cost per unit (EGP)') as HTMLInputElement).value).toBe('3')
    checkbox.click();await settle()
    expect((field(root,'Additional untracked cost (EGP)') as HTMLInputElement).value).toBe('0')
    button(root,'Add linked material').click();await settle()
    input(field(root,'Select material and unit'),'mat');input(field(root,'Material quantity per sale unit'),'1')
    await settle();root.querySelector('form')!.dispatchEvent(new Event('submit',{bubbles:true,cancelable:true}));await settle()
    expect(dispatch).toHaveBeenCalledWith({type:'save_product',variantId:'tea',name:'Tea',unit:'cup',priceMinor:1000,manualCostMinor:300,extraCostMinor:0,autoDeduct:true,ingredients:[{packId:'mat',quantityMicros:1000000}]})
  })
  it('sends exact fractional quantities and price confirmation from cash checkout',async()=>{
    setLocale('en')
    dispatch.mockImplementation(async a=>a.type==='catalog'?{kind:'catalog',data:[item]}:{kind:'invoice',data:{id:'invoice',time:'2026-01-01T12:00:00Z',totalMinor:250,reversalOf:null,reversed:false,items:[]}})
    const root=await mount('/pos','pos')
    root.querySelector<HTMLButtonElement>('.biz-product')!.click();await settle()
    input(field(root,'Quantity · cup'),'0.25');await settle()
    button(root,'Cash checkout').click();await settle()
    expect(dispatch).toHaveBeenCalledWith(expect.objectContaining({type:'checkout',lines:[{variantId:'tea',quantityMicros:250000}],expectedTotalMinor:250}))
    expect(root.textContent).toContain('Invoice recorded')
  })
})
