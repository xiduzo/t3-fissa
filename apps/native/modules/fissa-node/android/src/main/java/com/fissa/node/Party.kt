package com.fissa.node

import android.annotation.SuppressLint
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.util.Log
import org.json.JSONException
import org.json.JSONObject

/**
 * Decides when the app goes on off the screen: while this phone is in a party
 * that is not over, `PartyService` keeps it going.
 *
 * It follows the glance, in native code, so it does the same when the activity
 * is gone. Everything runs on the main thread, where the service lives too.
 */
// The context is the application's, which is there as long as the process.
@SuppressLint("StaticFieldLeak")
internal object Party {
  private const val LOG = "FissaParty"

  private val main = Handler(Looper.getMainLooper())
  private var context: Context? = null

  /** The party this phone is in, from the last glance. Null: none, or it is over. */
  var now: JSONObject? = null
    private set

  private var onScreen = true
  private var awake = true
  private var service: PartyService? = null

  /** The system refused the service. It is asked again when the app is back on the screen. */
  private var refused = false

  fun glance(context: Context, json: String) = onMain {
    this.context = context
    now = try {
      JSONObject(json).optJSONObject("party")?.takeUnless { it.optBoolean("over") }
    } catch (odd: JSONException) {
      Log.w(LOG, "a glance that cannot be read", odd)
      return@onMain
    }
    settle()
  }

  fun screen(on: Boolean) = onMain {
    onScreen = on
    if (on) {
      refused = false
      service?.unhide()
    }
    settle()
  }

  /** The owner answered whether the app may notify: show it again, now for real. */
  fun mayNotify() = onMain { settle() }

  // What the service says. It is on the main thread already.

  fun began(service: PartyService) {
    this.service = service
    settle()
  }

  fun refused(why: RuntimeException) {
    Log.w(LOG, "the system does not let the party go on off the screen", why)
    refused = true
  }

  fun ended(service: PartyService) {
    if (this.service === service) this.service = null
    settle()
  }

  private fun settle() {
    val party = now
    val running = service
    if (party == null) {
      service = null
      running?.stopSelf()
    } else if (running == null) {
      begin()
    } else {
      running.show(party)
    }
    if (party != null && onScreen) Pump.module()?.askToNotify()

    // Without the service a phone off the screen answers nobody.
    val awake = onScreen || service != null
    if (awake == this.awake) return
    this.awake = awake
    if (awake) {
      FissaNodeModule.finder?.resume()
      Radio.running()?.resume()
    } else {
      FissaNodeModule.finder?.pause()
      Radio.running()?.pause()
    }
  }

  private fun begin() {
    val context = context ?: return
    if (refused) return
    try {
      // Not `startForegroundService`: that ends the app when the party is over
      // before the service got to run. The app is on the screen, so this works.
      context.startService(PartyService.intent(context))
    } catch (why: RuntimeException) {
      refused(why)
    }
  }

  private fun onMain(step: () -> Unit) {
    main.post(step)
  }
}
