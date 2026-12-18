package com.mkcoffee.pos

import android.app.Activity
import android.content.Context
import android.print.PrintAttributes
import android.print.PrintManager
import android.webkit.WebView
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

@TauriPlugin
class ReceiptPlugin(private val activity: Activity) : Plugin(activity) {
  private var receiptView: WebView? = null

  override fun load(webView: WebView) {
    receiptView = webView
  }

  @Command
  fun print(invoke: Invoke) {
    activity.runOnUiThread {
      try {
        val webView = receiptView ?: throw IllegalStateException("Print view is unavailable")
        val manager = activity.getSystemService(Context.PRINT_SERVICE) as? PrintManager
          ?: throw IllegalStateException("Print service is unavailable")
        val settings = PrintAttributes.Builder()
          .setMediaSize(PrintAttributes.MediaSize.UNKNOWN_PORTRAIT)
          .setMinMargins(PrintAttributes.Margins.NO_MARGINS)
          .build()
        manager.print("MK COFFEE", webView.createPrintDocumentAdapter("MK COFFEE"), settings)
        invoke.resolve()
      } catch (_: Exception) {
        invoke.reject("print_unavailable")
      }
    }
  }
}
