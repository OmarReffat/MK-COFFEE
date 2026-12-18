<script setup lang="ts">
import { ref } from 'vue'
import { t } from '../localization'
import { useRequest } from '../pos/useRequest'
import { shop } from './transport'
const props=defineProps<{id:string; name:string; inventory?:boolean}>()
const emit=defineEmits<{deleted:[]}>()
const dialog=ref<HTMLDialogElement>()
const reason=ref('')
const password=ref('')
const dependencies=ref<{name:string;condition:string;quantity:number|null}[]>([])
const {busy,error,run}=useRequest()
function open(){
  reason.value=''; password.value=''; dependencies.value=[]
  dialog.value?.showModal()
  void run(()=>shop<typeof dependencies.value>({type:'archive',request:{type:'inspect',id:props.id,inventory:!!props.inventory}}),rows=>{dependencies.value=rows})
}
function remove(){
  const secret=password.value
  password.value=''
  void run(()=>shop({type:'archive',request:{type:'delete',id:props.id,inventory:!!props.inventory,reason:reason.value,password:secret}}),()=>{
    dialog.value?.close();emit('deleted')
  })
}
</script>
<template>
  <button type="button" class="ui-button px-3 text-mk-red" @click="open">{{ t('archiveDelete') }}</button>
  <dialog ref="dialog" class="surface table-dialog" :aria-label="t('archiveDelete')" @close="password=''">
    <form class="pos-form" @submit.prevent="remove">
      <h2 class="font-black">{{ t('archiveDelete') }} · {{ name }}</h2>
      <p>{{ t('archiveConsequences') }}</p>
      <ul v-if="dependencies.length"><li v-for="(entry,index) in dependencies" :key="index">{{ entry.name }} · {{ entry.condition }} {{ entry.quantity }}</li></ul>
      <label>{{ t('cancelDeleteReason') }}<input v-model="reason" required maxlength="300" class="pos-input" /></label>
      <label>{{ t('adminPassword') }}<input v-model="password" required type="password" autocomplete="current-password" class="pos-input" /></label>
      <p v-if="error" role="alert">{{ t(error) }}</p>
      <div class="pos-tools"><button class="ui-primary px-3" :disabled="busy || !!dependencies.length">{{ t('archiveDelete') }}</button>
        <button type="button" class="ui-button px-3" @click="dialog?.close()">{{ t('dismiss') }}</button></div>
    </form>
  </dialog>
</template>
