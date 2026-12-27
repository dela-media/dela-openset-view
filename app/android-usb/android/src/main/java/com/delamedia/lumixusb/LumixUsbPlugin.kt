// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
package com.delamedia.lumixusb

import android.app.Activity
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbDeviceConnection
import android.hardware.usb.UsbManager
import android.os.Build
import android.view.WindowManager
import android.webkit.WebView
import androidx.core.content.ContextCompat
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.util.concurrent.ConcurrentHashMap

@InvokeArg
class PathArgs {
    lateinit var path: String
}

/** Finds USB cameras, asks for permission and hands the file descriptor to the Rust core. */
@TauriPlugin
class LumixUsbPlugin(private val activity: Activity) : Plugin(activity) {
    private val action = activity.packageName + ".USB_PERMISSION"
    private val usb get() = activity.getSystemService(Context.USB_SERVICE) as UsbManager

    /** The descriptor is only valid as long as the connection object lives. */
    private val connections = ConcurrentHashMap<String, UsbDeviceConnection>()

    override fun load(webView: WebView) {
        super.load(webView)
        // A monitor must not go dark.
        activity.runOnUiThread { activity.window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) }
    }

    @Command
    fun list(invoke: Invoke) {
        val devices = JSArray()
        for (d in usb.deviceList.values) {
            val o = JSObject()
            o.put("path", d.deviceName)
            o.put("name", d.productName ?: "Lumix")
            o.put("vendor", d.vendorId)
            o.put("product", d.productId)
            devices.put(o)
        }
        val result = JSObject()
        result.put("devices", devices)
        invoke.resolve(result)
    }

    @Command
    fun open(invoke: Invoke) {
        val path = invoke.parseArgs(PathArgs::class.java).path
        val device = usb.deviceList[path] ?: return invoke.reject("USB device is gone")
        if (usb.hasPermission(device)) return connect(device, invoke)

        val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) {
                activity.unregisterReceiver(this)
                if (usb.hasPermission(device)) connect(device, invoke) else invoke.reject("Access to the camera was not allowed")
            }
        }
        // One action per device, so that two cameras do not take each other's answer.
        val own = action + path
        ContextCompat.registerReceiver(activity, receiver, IntentFilter(own), ContextCompat.RECEIVER_NOT_EXPORTED)
        // Android writes the answer into the intent, therefore mutable; and therefore only for this app.
        val flags = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0
        val answer = PendingIntent.getBroadcast(activity, path.hashCode(), Intent(own).setPackage(activity.packageName), flags)
        usb.requestPermission(device, answer)
    }

    private fun connect(device: UsbDevice, invoke: Invoke) {
        val connection = usb.openDevice(device) ?: return invoke.reject("Android could not open the camera")
        connections.put(device.deviceName, connection)?.close()
        val result = JSObject()
        result.put("fd", connection.fileDescriptor)
        invoke.resolve(result)
    }

    @Command
    fun close(invoke: Invoke) {
        connections.remove(invoke.parseArgs(PathArgs::class.java).path)?.close()
        invoke.resolve()
    }
}
