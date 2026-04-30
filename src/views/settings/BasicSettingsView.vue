<script setup lang="ts">
import { ref, watch } from 'vue'
import type { FormInstance, FormRules } from 'element-plus'
import { ElMessage, ElMessageBox } from 'element-plus'
import { onBeforeRouteLeave } from 'vue-router'

import { useSettingsStore } from '@/stores/settings'

const settingsStore = useSettingsStore()
const outputFormRef = ref<FormInstance>()
const ownerFormRef = ref<FormInstance>()
const bankFormRef = ref<FormInstance>()

// 是否有未保存的修改
const isDirty = ref(false)

// 监听 basic 变化，标记为脏状态
watch(
  () => settingsStore.basic,
  () => { isDirty.value = true },
  { deep: true }
)

// 路由离开时提醒
onBeforeRouteLeave(async () => {
  if (!isDirty.value) return true
  try {
    await ElMessageBox.confirm(
      '当前基本设置有未保存的修改，确定离开吗？',
      '未保存提醒',
      {
        confirmButtonText: '离开（放弃修改）',
        cancelButtonText: '留下继续编辑',
        type: 'warning'
      }
    )
    return true
  } catch {
    return false // 取消离开
  }
})

const rules: FormRules = {
  outputDir: [{ required: true, message: '请选择产出目录', trigger: 'blur' }],
  copyrightOwner: [{ required: true, message: '请输入著作权人名称', trigger: 'blur' }],
  address: [{ required: true, message: '请输入详细地址', trigger: 'blur' }],
  postalCode: [{ pattern: /^\d{6}$/, message: '邮政编码必须为 6 位数字', trigger: 'blur' }],
  contactPerson: [{ required: true, message: '请输入联系人', trigger: 'blur' }],
  phone: [{ required: true, message: '请输入电话号码', trigger: 'blur' }],
  email: [{ type: 'email', message: '请输入有效邮箱地址', trigger: 'blur' }],
  mobile: [{ pattern: /^1[3-9]\d{9}$/, message: '请输入有效手机号', trigger: 'blur' }],
  bankName: [{ required: true, message: '请输入开户银行', trigger: 'blur' }],
  bankAccount: [{ required: true, message: '请输入银行账号', trigger: 'blur' }],
  applicantName: [{ required: true, message: '请输入申请人名称', trigger: 'blur' }]
}

async function handleSave() {
  const validations = await Promise.all([
    outputFormRef.value?.validate().catch(() => false) ?? true,
    ownerFormRef.value?.validate().catch(() => false) ?? true,
    bankFormRef.value?.validate().catch(() => false) ?? true
  ])
  if (validations.some((item) => item !== true)) {
    ElMessage.warning('请检查表单必填项')
    return
  }
  try {
    await settingsStore.saveBasic()
    isDirty.value = false // 保存成功，重置脏状态
    ElMessage.success('基本信息已保存')
  } catch (e) {
    ElMessage.error('保存失败，请重试')
  }
}
</script>

<template>
  <div class="panel-grid">
    <!-- 未保存提示条 -->
    <el-alert
      v-if="isDirty"
      title="当前有未保存的修改，请点击「保存」按钮后再离开。"
      type="warning"
      :closable="false"
      show-icon
    />

    <el-card shadow="never">
      <template #header>产出资源目录</template>
      <el-form ref="outputFormRef" :model="settingsStore.basic" :rules="rules" label-width="140px">
        <el-form-item label="资源目录" prop="outputDir">
          <el-input v-model="settingsStore.basic.outputDir">
            <template #append>
              <el-button @click="settingsStore.chooseOutputDir">选择目录</el-button>
            </template>
          </el-input>
        </el-form-item>
      </el-form>
    </el-card>

    <el-card shadow="never">
      <template #header>著作权人信息</template>
      <el-form ref="ownerFormRef" :model="settingsStore.basic" :rules="rules" label-width="140px">
        <el-form-item label="著作权人名称" prop="copyrightOwner">
          <el-input v-model="settingsStore.basic.copyrightOwner" />
        </el-form-item>
        <el-form-item label="详细地址" prop="address">
          <el-input v-model="settingsStore.basic.address" />
        </el-form-item>
        <el-form-item label="邮政编码" prop="postalCode">
          <el-input v-model="settingsStore.basic.postalCode" />
        </el-form-item>
        <el-form-item label="联系人" prop="contactPerson">
          <el-input v-model="settingsStore.basic.contactPerson" />
        </el-form-item>
        <el-form-item label="电话号码" prop="phone">
          <el-input v-model="settingsStore.basic.phone" />
        </el-form-item>
        <el-form-item label="Email" prop="email">
          <el-input v-model="settingsStore.basic.email" />
        </el-form-item>
        <el-form-item label="手机号码" prop="mobile">
          <el-input v-model="settingsStore.basic.mobile" />
        </el-form-item>
        <el-form-item label="传真号码">
          <el-input v-model="settingsStore.basic.fax" />
        </el-form-item>
      </el-form>
    </el-card>

    <el-card shadow="never">
      <template #header>银行信息</template>
      <el-form ref="bankFormRef" :model="settingsStore.basic" :rules="rules" label-width="140px">
        <el-form-item label="开户银行" prop="bankName">
          <el-input v-model="settingsStore.basic.bankName" />
        </el-form-item>
        <el-form-item label="银行账号" prop="bankAccount">
          <el-input v-model="settingsStore.basic.bankAccount" />
        </el-form-item>
        <el-form-item label="申请人名称" prop="applicantName">
          <el-input v-model="settingsStore.basic.applicantName" />
        </el-form-item>
      </el-form>
      <div class="settings-actions">
        <el-button type="primary" @click="handleSave">
          {{ isDirty ? '保存（有未保存修改）' : '保存' }}
        </el-button>
      </div>
    </el-card>
  </div>
</template>
