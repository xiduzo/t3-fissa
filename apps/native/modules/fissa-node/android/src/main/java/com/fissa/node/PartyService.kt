package com.fissa.node

import android.annotation.SuppressLint
import android.app.Notification
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.PowerManager
import android.util.Log
import androidx.core.app.NotificationChannelCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.app.ServiceCompat
import java.util.Locale
import java.util.TimeZone
import kotlin.concurrent.thread
import org.json.JSONArray
import org.json.JSONObject

/**
 * Keeps the app going while this phone is in a party: with the screen off,
 * with another app in front, and after a swipe out of the recent apps, as a
 * music app does. Its notification says what plays and has the way out.
 *
 * `Party` starts and stops it. The node lives in this process, not in here:
 * once the system ends the process there is no party to go on with, so the
 * service does not come back by itself.
 */
class PartyService : Service() {
  private var wake: PowerManager.WakeLock? = null
  private var shows = false

  /** The owner swiped the notification away. It stays away until the app is on the screen again. */
  private var hidden = false

  override fun onBind(intent: Intent?) = null

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    when (intent?.action) {
      // The node takes a moment. Then the glance has no party, and that stops this.
      LEAVE -> thread(name = "fissa-leave") {
        Log.i(LOG, "leave: ${FissaNodeModule.node("leave", "{}")}")
      }
      HIDE -> hidden = true
    }
    val party = Party.now
    if (party == null) {
      stopSelf()
    } else if (!shows) {
      try {
        ServiceCompat.startForeground(
          this, ID, notification(party), ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE)
        shows = true
        Party.began(this)
      } catch (why: RuntimeException) {
        // The app left the screen in between, or the system wants something more.
        Party.refused(why)
        stopSelf()
      }
    }
    return START_NOT_STICKY
  }

  override fun onDestroy() {
    wake?.let { if (it.isHeld) it.release() }
    wake = null
    Party.ended(this)
    super.onDestroy()
  }

  internal fun unhide() {
    hidden = false
  }

  /** Something about the party changed. */
  internal fun show(party: JSONObject) {
    stayAwake(party)
    if (hidden) return
    try {
      NotificationManagerCompat.from(this).notify(ID, notification(party))
    } catch (_: SecurityException) {
      // The owner does not want notifications. The service runs without.
    }
  }

  /**
   * With the screen off the processor sleeps, and with it the timers that
   * start the next song and keep the links to the others. This holds it awake
   * until a while after the song that plays. Every song and every change moves
   * that on, so only a party where nothing happens any more lets the phone sleep.
   */
  private fun stayAwake(party: JSONObject) {
    val wake = wake ?: (getSystemService(Context.POWER_SERVICE) as PowerManager)
      .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "fissa:party")
      .apply { setReferenceCounted(false) }
      .also { wake = it }
    val ends = party.optJSONObject("playing")?.optLong("endsAtMs") ?: 0
    val left = (ends - System.currentTimeMillis()).coerceIn(0, LONGEST_MS)
    wake.acquire(left + QUIET_MS)
  }

  // The notification.

  // Android 13 asks the owner first. Refused, nothing is shown and nothing breaks.
  @SuppressLint("NotificationPermission")
  private fun notification(party: JSONObject): Notification {
    NotificationManagerCompat.from(this).createNotificationChannel(
      NotificationChannelCompat.Builder(CHANNEL, NotificationManagerCompat.IMPORTANCE_LOW)
        .setName("The fissa you are in")
        .setDescription("What plays and what is next, for as long as you are there.")
        .setShowBadge(false)
        .build())

    val playing = party.optJSONObject("playing")
    val quiet = if (party.optInt("waiting") == 0) {
      "The dancefloor is empty" to "Add a song to get the party going."
    } else {
      "Quiet in here" to "The queue is ready. It starts when the speaker does."
    }
    val title = playing?.optString("name") ?: quiet.first
    val line = playing?.let(::artists) ?: quiet.second
    val next = party.optJSONObject("next")?.let { "\nNext: ${it.optString("name")} · ${artists(it)}" }

    val builder = NotificationCompat.Builder(this, CHANNEL)
      .setSmallIcon(R.drawable.fissa_note)
      .setColor(ACCENT)
      .setSubText(party.optString("name").ifBlank { null })
      .setContentTitle(title)
      .setContentText(line)
      .setStyle(NotificationCompat.BigTextStyle().bigText(line + next.orEmpty()))
      .setCategory(NotificationCompat.CATEGORY_SERVICE)
      .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
      .setOngoing(true)
      .setSilent(true)
      .setShowWhen(false)
      // Android 16 puts it on top, and what is left of the song in the status bar.
      .setRequestPromotedOngoing(true)
      .setContentIntent(open())
      .setDeleteIntent(tell(HIDE))
      .addAction(0, "Leave fissa", tell(LEAVE))

    val ends = playing?.optLong("endsAtMs") ?: 0
    if (ends > System.currentTimeMillis()) {
      // The system counts down by itself. A progress bar would need us every second.
      builder.setWhen(ends).setShowWhen(true).setUsesChronometer(true).setChronometerCountDown(true)
    }
    return builder.build()
  }

  /** "E · Artist, Artist": a line of text has no room for the drawn mark. */
  private fun artists(track: JSONObject): String {
    val names = track.optJSONArray("artists") ?: JSONArray()
    val line = (0 until names.length()).joinToString(", ") { names.optString(it) }
    return if (track.optBoolean("explicit")) "${if (inSouthKorea()) "19" else "E"} · $line" else line
  }

  /** The law there asks for "19" at an explicit song. The same rule as in `Explicit.tsx`. */
  private fun inSouthKorea() =
    Locale.getDefault().country == "KR" || TimeZone.getDefault().id == "Asia/Seoul"

  private fun open(): PendingIntent? =
    packageManager.getLaunchIntentForPackage(packageName)?.let {
      PendingIntent.getActivity(this, 0, it, PendingIntent.FLAG_IMMUTABLE)
    }

  private fun tell(action: String): PendingIntent =
    PendingIntent.getService(this, 0, intent(this).setAction(action), PendingIntent.FLAG_IMMUTABLE)

  companion object {
    private const val LOG = "FissaParty"
    private const val CHANNEL = "party"
    private const val ID = 1
    private const val LEAVE = "com.fissa.node.LEAVE"
    private const val HIDE = "com.fissa.node.HIDE"

    /** The accent of the app's own theme, Pinkey. A glance does not say the party's. */
    private const val ACCENT = 0xFFFF5FE5.toInt()

    /** How long a party may be silent before the phone may sleep. */
    private const val QUIET_MS = 30 * 60_000L

    /** What a song may count for, so that a wrong clock cannot hold the phone awake for days. */
    private const val LONGEST_MS = 2 * 60 * 60_000L

    internal fun intent(context: Context) = Intent(context, PartyService::class.java)
  }
}
