package io.github.gbarr3t0.opendoor

import android.app.Activity
import android.graphics.Color
import android.net.http.SslError
import android.os.Build
import android.os.Bundle
import android.view.Gravity
import android.view.inputmethod.EditorInfo
import android.webkit.CookieManager
import android.webkit.PermissionRequest
import android.webkit.SslErrorHandler
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import android.widget.Toast
import java.net.URI
import java.net.URLEncoder
import java.nio.charset.StandardCharsets
import java.util.Locale

/** Minimal Android WebView shell. The platform WebView remains responsible for rendering. */
class MainActivity : Activity() {
    private lateinit var webView: WebView
    private lateinit var address: EditText
    private lateinit var status: TextView
    private lateinit var progress: ProgressBar

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        buildUi()
        configureWebView()
        if (savedInstanceState != null) {
            webView.restoreState(savedInstanceState)
        }
    }

    private fun buildUi() {
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.rgb(248, 247, 252))
        }

        val toolbar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(8), dp(8), dp(8), dp(6))
        }

        val back = toolButton("‹", "Voltar") { if (webView.canGoBack()) webView.goBack() }
        val forward = toolButton("›", "Avançar") { if (webView.canGoForward()) webView.goForward() }
        val reload = toolButton("↻", "Recarregar") { webView.reload() }
        address = EditText(this).apply {
            hint = "Endereço ou pesquisa"
            singleLine = true
            textSize = 15f
            setSelectAllOnFocus(true)
            imeOptions = EditorInfo.IME_ACTION_GO
            inputType = android.text.InputType.TYPE_CLASS_TEXT
            setPadding(dp(12), 0, dp(12), 0)
        }
        val addressParams = LinearLayout.LayoutParams(0, dp(48), 1f).apply {
            setMargins(dp(4), 0, dp(4), 0)
        }
        toolbar.addView(back)
        toolbar.addView(forward)
        toolbar.addView(reload)
        toolbar.addView(address, addressParams)
        toolbar.addView(toolButton("Ir", "Abrir endereço ou pesquisar") { navigateFromAddress() })
        address.setOnEditorActionListener { _, actionId, event ->
            if (actionId == EditorInfo.IME_ACTION_GO || event?.keyCode == android.view.KeyEvent.KEYCODE_ENTER) {
                navigateFromAddress()
                true
            } else {
                false
            }
        }

        progress = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 100
            visibility = ProgressBar.GONE
        }
        status = TextView(this).apply {
            text = "OpenDoor · navegação experimental"
            textSize = 12f
            setTextColor(Color.rgb(92, 89, 105))
            setPadding(dp(12), dp(5), dp(12), dp(5))
        }
        webView = WebView(this)

        root.addView(toolbar)
        root.addView(progress, LinearLayout.LayoutParams(-1, dp(3)))
        root.addView(webView, LinearLayout.LayoutParams(-1, 0, 1f))
        root.addView(status)
        setContentView(root)
    }

    private fun configureWebView() {
        webView.settings.apply {
            javaScriptEnabled = true // Needed by modern sites; file-origin access remains disabled.
            javaScriptCanOpenWindowsAutomatically = false
            setSupportMultipleWindows(false)
            allowFileAccess = false
            allowContentAccess = false
            allowFileAccessFromFileURLs = false
            allowUniversalAccessFromFileURLs = false
            mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
            domStorageEnabled = true
            mediaPlaybackRequiresUserGesture = true
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) safeBrowsingEnabled = true
        }

        // Reduce residual state between launches. Cookies are disabled for this prototype.
        val cookies = CookieManager.getInstance()
        cookies.setAcceptCookie(false)
        cookies.setAcceptThirdPartyCookies(webView, false)
        cookies.removeAllCookies(null)
        webView.clearCache(true)
        webView.clearHistory()
        webView.clearFormData()
        webView.clearSslPreferences()
        webView.clearMatches()
        webView.clearFocus()

        webView.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean =
                !isAllowedWebUrl(request.url.toString())

            @Suppress("DEPRECATION")
            override fun shouldOverrideUrlLoading(view: WebView, url: String): Boolean =
                !isAllowedWebUrl(url)

            override fun onPageFinished(view: WebView, url: String) {
                address.setText(url)
                status.text = "Pronto"
            }

            override fun onReceivedError(
                view: WebView,
                request: WebResourceRequest,
                error: WebResourceError
            ) {
                if (request.isForMainFrame) status.text = "Falha ao carregar: ${error.description}"
            }

            override fun onReceivedSslError(view: WebView, handler: SslErrorHandler, error: SslError) {
                handler.cancel() // Never bypass certificate errors.
                status.text = "Conexão bloqueada: certificado TLS inválido."
            }
        }

        webView.webChromeClient = object : WebChromeClient() {
            override fun onProgressChanged(view: WebView, newProgress: Int) {
                progress.progress = newProgress
                progress.visibility = if (newProgress in 1..99) ProgressBar.VISIBLE else ProgressBar.GONE
                if (newProgress in 1..99) status.text = "Carregando… $newProgress%"
            }

            override fun onPermissionRequest(request: PermissionRequest) {
                request.deny()
                status.text = "Permissão negada neste protótipo."
            }
        }
        webView.setDownloadListener { _, _, _, _, _ ->
            status.text = "Download bloqueado: ainda não há gerenciador de downloads."
        }
    }

    private fun navigateFromAddress() {
        when (val result = resolveInput(address.text.toString())) {
            is InputResult.Navigate -> load(result.url)
            is InputResult.Search -> load("https://duckduckgo.com/?q=${URLEncoder.encode(result.query, StandardCharsets.UTF_8.name())}")
            is InputResult.EasterEgg -> status.text = "Toc, toc… ninguém atendeu: a porta já estava aberta. 🚪"
            is InputResult.Error -> status.text = result.message
        }
    }

    private fun load(url: String) {
        if (!isAllowedWebUrl(url)) {
            status.text = "Navegação bloqueada: somente HTTP e HTTPS são aceitos."
            return
        }
        status.text = "Carregando…"
        webView.loadUrl(url)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        webView.saveState(outState)
        super.onSaveInstanceState(outState)
    }

    @Deprecated("Deprecated by Android; retained for backward-compatible WebView navigation")
    override fun onBackPressed() {
        if (this::webView.isInitialized && webView.canGoBack()) webView.goBack() else super.onBackPressed()
    }

    override fun onDestroy() {
        if (this::webView.isInitialized) {
            webView.stopLoading()
            webView.destroy()
        }
        super.onDestroy()
    }

    private fun toolButton(label: String, description: String, action: () -> Unit): Button =
        Button(this).apply {
            text = label
            contentDescription = description
            textSize = 14f
            minWidth = dp(42)
            setPadding(dp(6), 0, dp(6), 0)
            setOnClickListener { action() }
        }

    private fun dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()

    private sealed interface InputResult {
        data class Navigate(val url: String) : InputResult
        data class Search(val query: String) : InputResult
        data object EasterEgg : InputResult
        data class Error(val message: String) : InputResult
    }

    private fun resolveInput(raw: String): InputResult {
        val input = raw.trim()
        if (input.isEmpty()) return InputResult.Error("Digite um endereço ou uma pesquisa.")
        if (input.toByteArray(StandardCharsets.UTF_8).size > 2048) return InputResult.Error("Entrada longa demais.")
        if (input.any(Char::isISOControl)) return InputResult.Error("A entrada contém caracteres de controle.")
        if (input.lowercase(Locale.ROOT) in setOf("toc toc", "knock knock")) return InputResult.EasterEgg

        val explicitScheme = Regex("^[A-Za-z][A-Za-z0-9+.-]*:").containsMatchIn(input)
        val hostWithPort = Regex("^[^/:?#]+:\\d+(?:[/?#].*)?$").matches(input)
        if (explicitScheme && !hostWithPort) {
            return if (isAllowedWebUrl(input)) InputResult.Navigate(input)
            else InputResult.Error("Esquema ou endereço não permitido. Use HTTP ou HTTPS.")
        }

        if (input.any(Char::isWhitespace)) return InputResult.Search(input)
        val candidate = "https://$input"
        val uri = runCatching { URI(candidate) }.getOrNull()
        val host = uri?.host?.lowercase(Locale.ROOT)
        val looksLikeAddress = host != null &&
            (host == "localhost" || host.contains('.') || host.matches(Regex("\\d{1,3}(\\.\\d{1,3}){3}")) || host.startsWith("["))
        return if (looksLikeAddress && isAllowedWebUrl(candidate)) InputResult.Navigate(candidate)
        else InputResult.Search(input)
    }

    private fun isAllowedWebUrl(value: String): Boolean {
        if (value.isBlank() || value.toByteArray(StandardCharsets.UTF_8).size > 2048 || value.any(Char::isISOControl)) return false
        val uri = runCatching { URI(value) }.getOrNull() ?: return false
        val scheme = uri.scheme?.lowercase(Locale.ROOT) ?: return false
        val host = uri.host ?: return false
        return scheme in setOf("http", "https") && host.isNotBlank() && uri.rawUserInfo == null && uri.port in -1..65535
    }
}
