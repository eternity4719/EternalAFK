package com.mcyyy.eternal_afk

import android.Manifest
import android.annotation.SuppressLint
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.provider.Settings
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    AfkService.start(this)
    // 权限只在第一次打开时问:划掉再打开、拒绝过的,都不再弹(拒绝了也能挂,设置页有「退出」)
    val prefs = getSharedPreferences("afk", MODE_PRIVATE)
    if (prefs.getBoolean("asked", false)) return
    prefs.edit().putBoolean("asked", true).apply()
    // 通知权限(安卓 13 起要问):不给也能挂,只是看不到常驻通知
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
      checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
    ) {
      requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 1)
    }
    askIgnoreBatteryOptimizations()
  }

  /** 不加白名单的话,国产系统锁屏一阵子就把后台网络掐了。已经加过就不问 */
  @SuppressLint("BatteryLife")
  private fun askIgnoreBatteryOptimizations() {
    val power = getSystemService(PowerManager::class.java)
    if (power.isIgnoringBatteryOptimizations(packageName)) return
    runCatching {
      startActivity(Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:$packageName")))
    }
  }
}
