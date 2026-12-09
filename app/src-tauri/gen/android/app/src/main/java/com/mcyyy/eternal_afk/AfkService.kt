package com.mcyyy.eternal_afk

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.os.PowerManager

/**
 * 挂机保活:前台服务 + 常驻通知 + 不让 CPU 睡的唤醒锁。
 *
 * 挂机的号跑在 Rust 那边的线程里,和界面无关;只要进程活着、CPU 不睡,锁屏、切走、从最近任务里划掉都照样挂。
 * 通知上的「退出」(或设置页的「退出」)才真的结束进程:交给 Rust 先让号下线、统计落盘再结束。
 * 界面全没了进程不退,是 Rust 那边 android.rs 拦的。
 */
class AfkService : Service() {
    private var wakeLock: PowerManager.WakeLock? = null

    override fun onCreate() {
        super.onCreate()
        val channel = NotificationChannel(CHANNEL, "挂机运行中", NotificationManager.IMPORTANCE_LOW)
        channel.description = "永恒挂机在后台运行时的常驻通知"
        channel.setShowBadge(false)
        getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startForeground(ID, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        } else {
            startForeground(ID, notification())
        }
        wakeLock = getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "EternalAFK::afk")
            .apply {
                setReferenceCounted(false)
                acquire()
            }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_QUIT) {
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
            // 交给 Rust:所有号下线、统计落盘再结束进程。库没加载(理论上不会)就直接结束
            try {
                nativeQuit()
            } catch (e: UnsatisfiedLinkError) {
                android.os.Process.killProcess(android.os.Process.myPid())
            }
        }
        // 进程被系统杀了就别自己拉起来:挂机逻辑跟着界面一起启动,光有服务没用
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        wakeLock?.release()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun notification(): Notification {
        val open = PendingIntent.getActivity(
            this, 0,
            Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE,
        )
        val quit = PendingIntent.getService(
            this, 1,
            Intent(this, AfkService::class.java).setAction(ACTION_QUIT),
            PendingIntent.FLAG_IMMUTABLE,
        )
        return Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_stat_afk)
            .setContentTitle("永恒挂机正在运行")
            .setContentText("锁屏、切到别的应用都会接着挂。点这里回到程序")
            .setContentIntent(open)
            .setOngoing(true)
            .addAction(Notification.Action.Builder(null, "退出", quit).build())
            .build()
    }

    companion object {
        private const val CHANNEL = "afk"
        private const val ID = 1
        private const val ACTION_QUIT = "com.mcyyy.eternal_afk.QUIT"

        /** Rust 那边 android.rs 里实现 */
        @JvmStatic
        private external fun nativeQuit()

        fun start(context: Context) {
            context.startForegroundService(Intent(context, AfkService::class.java))
        }
    }
}
