package com.fissa.node

import android.content.Context
import java.lang.ref.WeakReference
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.thread
import kotlin.concurrent.withLock

/**
 * Carries what the node says to JavaScript and to the service, as it happens.
 *
 * Two threads sleep in the node until there is something new: one for the
 * view, one for the glance. They start once and live as long as the process,
 * like the node does. The module object does not: a JavaScript reload makes a
 * new one. So the pump holds the newest, and weakly.
 */
internal object Pump {
  private const val WAIT_MS = 5000

  private val started = AtomicBoolean()
  private val gate = ReentrantLock()
  private val moved = gate.newCondition()

  private var newest = WeakReference<FissaNodeModule>(null)
  private var onScreen = true

  @Volatile private var glance: String? = null

  /** The module JavaScript talks to now, if there is one. */
  fun module(): FissaNodeModule? = gate.withLock { newest.get() }

  fun attach(module: FissaNodeModule) = change { newest = WeakReference(module) }

  fun screen(on: Boolean) = change { onScreen = on }

  /** JavaScript started or stopped listening to something. */
  fun listening() = change {}

  private fun change(step: () -> Unit) = gate.withLock {
    step()
    moved.signalAll()
  }

  /** The node runs. Safe to call again. */
  fun start(context: Context) {
    if (!started.compareAndSet(false, true)) return
    val app = context.applicationContext
    thread(name = "fissa-view") {
      while (true) {
        awaitWatcher()
        FissaNodeModule.next("view", WAIT_MS)?.let { module()?.say("view", it) }
      }
    }
    thread(name = "fissa-glance") {
      while (true) {
        val news = FissaNodeModule.next("glance", WAIT_MS) ?: continue
        glance = news
        Party.glance(app, news)
        module()?.say("glance", news)
      }
    }
  }

  /** The last glance, for a listener that came after it. */
  fun sayGlance(module: FissaNodeModule) {
    glance?.let { module.say("glance", it) }
  }

  /** A view is large and only a screen shows it. Off the screen nobody asks for one. */
  private fun awaitWatcher() = gate.withLock {
    while (!onScreen || newest.get()?.watchesView != true) moved.await()
  }
}
