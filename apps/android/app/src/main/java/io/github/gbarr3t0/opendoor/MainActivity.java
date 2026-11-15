package io.github.gbarr3t0.opendoor;

import android.app.Activity;
import android.app.AlertDialog;
import android.os.Bundle;
import android.text.InputType;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.EditText;
import android.widget.HorizontalScrollView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONObject;

import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/** Experimental Android WebView shell. Not audited; Tor is intentionally not advertised as available. */
public final class MainActivity extends Activity {
    private static final int MAX_TABS = 8;
    private static final String HOME = "https://duckduckgo.com/";
    private final List<WebView> tabs = new ArrayList<>();
    private final List<String> history = new ArrayList<>();
    private LinearLayout root, tabStrip;
    private EditText address;
    private int activeTab = -1;
    private boolean javascriptEnabled = true;
    private String searchProvider = "DuckDuckGo";

    @Override public void onCreate(Bundle saved) {
        super.onCreate(saved);
        buildUi();
        addTab(HOME);
    }

    private void buildUi() {
        root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        LinearLayout toolbar = new LinearLayout(this);
        address = new EditText(this);
        address.setSingleLine(true);
        address.setHint("Endereço ou pesquisa");
        address.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        Button go = button("Ir", () -> navigate(address.getText().toString()));
        Button add = button("+", () -> addTab(HOME));
        Button menu = button("⋮", this::showMenu);
        toolbar.addView(address, new LinearLayout.LayoutParams(0, dp(48), 1));
        toolbar.addView(go); toolbar.addView(add); toolbar.addView(menu);
        HorizontalScrollView stripScroll = new HorizontalScrollView(this);
        tabStrip = new LinearLayout(this);
        stripScroll.addView(tabStrip);
        root.addView(toolbar); root.addView(stripScroll);
        setContentView(root);
        address.setOnEditorActionListener((v, action, event) -> { navigate(address.getText().toString()); return true; });
    }

    private Button button(String text, Runnable action) {
        Button button = new Button(this); button.setText(text); button.setOnClickListener(v -> action.run()); return button;
    }

    private int dp(int value) { return (int)(value * getResources().getDisplayMetrics().density); }

    private void addTab(String url) {
        if (tabs.size() >= MAX_TABS) { toast("Limite de 8 abas atingido."); return; }
        WebView web = new WebView(this);
        WebSettings settings = web.getSettings();
        settings.setJavaScriptEnabled(javascriptEnabled);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setJavaScriptCanOpenWindowsAutomatically(false);
        settings.setSupportMultipleWindows(false);
        settings.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        web.setWebViewClient(new WebViewClient() {
            @Override public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                String scheme = request.getUrl().getScheme();
                return !("https".equalsIgnoreCase(scheme) || "http".equalsIgnoreCase(scheme));
            }
            @Override public void onPageFinished(WebView view, String url) {
                if (url != null && (url.startsWith("https://") || url.startsWith("http://"))) {
                    address.setText(url);
                    if (history.isEmpty() || !history.get(history.size() - 1).equals(url)) history.add(url);
                }
            }
        });
        tabs.add(web);
        root.addView(web, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1));
        int index = tabs.size() - 1;
        Button tab = button("Aba " + (index + 1), () -> activateTab(index));
        tab.setTag(web);
        tabStrip.addView(tab);
        activateTab(index);
        web.loadUrl(url);
    }

    private void activateTab(int index) {
        if (index < 0 || index >= tabs.size()) return;
        activeTab = index;
        for (int i = 0; i < tabs.size(); i++) tabs.get(i).setVisibility(i == index ? View.VISIBLE : View.GONE);
        String url = tabs.get(index).getUrl();
        address.setText(url == null ? "" : url);
    }

    private void navigate(String text) {
        if (activeTab < 0 || text == null || text.trim().isEmpty()) return;
        String input = text.trim();
        String url;
        if (input.matches("(?i)^https?://.*")) url = input;
        else if (input.matches("(?i)^[a-z0-9.-]+(:[0-9]+)?(/.*)?$") && input.contains(".")) url = "https://" + input;
        else {
            try {
                String query = URLEncoder.encode(input, StandardCharsets.UTF_8.name());
                String base = "Bing".equals(searchProvider) ? "https://www.bing.com/search?q=" : "https://duckduckgo.com/?q=";
                url = base + query;
            } catch (Exception e) { toast("Não foi possível preparar a pesquisa."); return; }
        }
        tabs.get(activeTab).loadUrl(url);
    }

    private void showMenu() {
        String[] items = {"Adicionar favorito", "Favoritos", "Histórico", "Configurações", "Nova aba", "Fechar aba", "Tor (indisponível)"};
        new AlertDialog.Builder(this).setTitle("OpenDoor").setItems(items, (dialog, which) -> {
            switch (which) {
                case 0: addBookmark(); break;
                case 1: showBookmarks(); break;
                case 2: showHistory(); break;
                case 3: showSettings(); break;
                case 4: addTab(HOME); break;
                case 5: closeTab(); break;
                default: new AlertDialog.Builder(this).setMessage("Tor não está implementado. Este navegador não roteia tráfego pelo Tor.").setPositiveButton("OK", null).show();
            }
        }).show();
    }

    private void addBookmark() {
        if (activeTab < 0) return;
        String url = tabs.get(activeTab).getUrl();
        if (url == null || !(url.startsWith("https://") || url.startsWith("http://"))) { toast("Abra uma página HTTP(S) primeiro."); return; }
        JSONArray bookmarks = readBookmarks();
        for (int i = 0; i < bookmarks.length(); i++) if (url.equals(bookmarks.optJSONObject(i).optString("url"))) { toast("Já está nos favoritos."); return; }
        JSONObject item = new JSONObject();
        try { item.put("url", url); item.put("title", tabs.get(activeTab).getTitle() == null ? url : tabs.get(activeTab).getTitle()); bookmarks.put(item); getPreferences(0).edit().putString("bookmarks", bookmarks.toString()).apply(); toast("Favorito salvo."); }
        catch (Exception e) { toast("Não foi possível salvar o favorito."); }
    }

    private JSONArray readBookmarks() {
        try { return new JSONArray(getPreferences(0).getString("bookmarks", "[]")); }
        catch (Exception e) { return new JSONArray(); }
    }

    private void showBookmarks() {
        JSONArray items = readBookmarks();
        List<String> labels = new ArrayList<>(); List<String> urls = new ArrayList<>();
        for (int i = 0; i < items.length(); i++) { JSONObject item = items.optJSONObject(i); if (item != null) { labels.add(item.optString("title", item.optString("url"))); urls.add(item.optString("url")); } }
        if (labels.isEmpty()) { toast("Nenhum favorito salvo."); return; }
        new AlertDialog.Builder(this).setTitle("Favoritos").setItems(labels.toArray(new String[0]), (d, which) -> { if (activeTab >= 0) tabs.get(activeTab).loadUrl(urls.get(which)); }).setNegativeButton("Remover…", (d, w) -> removeBookmarkDialog()).setPositiveButton("Fechar", null).show();
    }

    private void removeBookmarkDialog() {
        JSONArray items = readBookmarks(); List<String> labels = new ArrayList<>(); List<String> urls = new ArrayList<>();
        for (int i = 0; i < items.length(); i++) { JSONObject item = items.optJSONObject(i); if (item != null) { labels.add(item.optString("title", item.optString("url"))); urls.add(item.optString("url")); } }
        if (labels.isEmpty()) { toast("Nenhum favorito para remover."); return; }
        new AlertDialog.Builder(this).setTitle("Remover favorito").setItems(labels.toArray(new String[0]), (d, which) -> { JSONArray kept = new JSONArray(); for (int i=0;i<items.length();i++) { JSONObject item=items.optJSONObject(i); if (item != null && !urls.get(which).equals(item.optString("url"))) kept.put(item); } getPreferences(0).edit().putString("bookmarks", kept.toString()).apply(); toast("Favorito removido."); }).show();
    }

    private void showHistory() {
        if (history.isEmpty()) { toast("Histórico vazio nesta sessão."); return; }
        String[] items = history.toArray(new String[0]);
        new AlertDialog.Builder(this).setTitle("Histórico da sessão").setItems(items, (d, which) -> { if (activeTab >= 0) tabs.get(activeTab).loadUrl(items[which]); }).setNeutralButton("Limpar", (d, w) -> history.clear()).setNegativeButton("Fechar", null).show();
    }

    private void showSettings() {
        String[] providers = {"DuckDuckGo", "Bing"};
        new AlertDialog.Builder(this).setTitle("Provedor de pesquisa").setSingleChoiceItems(providers, "Bing".equals(searchProvider) ? 1 : 0, (dialog, which) -> { searchProvider = providers[which]; getPreferences(0).edit().putString("search_provider", searchProvider).apply(); dialog.dismiss(); }).setPositiveButton("Concluído", null).show();
        searchProvider = getPreferences(0).getString("search_provider", "DuckDuckGo");
        new AlertDialog.Builder(this).setTitle("JavaScript").setMessage("JavaScript está " + (javascriptEnabled ? "ativado" : "desativado") + ". Alterne para mudar para abas futuras.").setPositiveButton(javascriptEnabled ? "Desativar" : "Ativar", (d,w) -> { javascriptEnabled = !javascriptEnabled; getPreferences(0).edit().putBoolean("javascript", javascriptEnabled).apply(); toast("Configuração aplicada a novas abas."); }).setNegativeButton("Cancelar", null).show();
    }

    private void closeTab() {
        if (activeTab < 0 || tabs.isEmpty()) return;
        WebView web = tabs.remove(activeTab); root.removeView(web); tabStrip.removeViewAt(activeTab); web.destroy();
        if (tabs.isEmpty()) { activeTab = -1; addTab(HOME); }
        else activateTab(Math.min(activeTab, tabs.size() - 1));
        for (int i = 0; i < tabStrip.getChildCount(); i++) ((Button)tabStrip.getChildAt(i)).setText("Aba " + (i + 1));
    }

    private void toast(String message) { Toast.makeText(this, message, Toast.LENGTH_SHORT).show(); }
    @Override public void onBackPressed() { if (activeTab >= 0 && tabs.get(activeTab).canGoBack()) tabs.get(activeTab).goBack(); else super.onBackPressed(); }
    @Override protected void onDestroy() { for (WebView web : tabs) { root.removeView(web); web.destroy(); } tabs.clear(); super.onDestroy(); }
}
