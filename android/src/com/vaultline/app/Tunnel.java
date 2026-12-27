package com.vaultline.app;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;

/**
 * The engine's way onto the internet. It asks for a website by name, Android looks the name up, and the bytes are passed
 * along unread: the engine does its own encryption. Only the engine knows the password.
 */
final class Tunnel implements Runnable {
    private final ServerSocket door;
    private final String pass, basic;

    /** `basic` is "v:" and the password in base 64, the way it arrives. */
    Tunnel(String pass, String basic) throws IOException {
        this.pass = pass;
        this.basic = basic;
        door = new ServerSocket(0, 50, InetAddress.getByAddress(new byte[] {127, 0, 0, 1}));
    }

    String address() {
        return "http://v:" + pass + "@127.0.0.1:" + door.getLocalPort();
    }

    @Override public void run() {
        while (true) {
            final Socket s;
            try {
                s = door.accept();
            } catch (IOException e) {
                return;
            }
            start(new Runnable() { @Override public void run() { serve(s); } });
        }
    }

    static void start(Runnable r) {
        Thread t = new Thread(r, "vaultline");
        t.setDaemon(true);
        t.start();
    }

    private void serve(final Socket in) {
        Socket out = null;
        try {
            in.setSoTimeout(20000);
            String head = head(in.getInputStream());
            String[] first = head.split("\r\n", 2)[0].split(" ");
            boolean known = false;
            for (String l : head.split("\r\n")) {
                int c = l.indexOf(':');
                if (c > 0 && l.substring(0, c).trim().equalsIgnoreCase("proxy-authorization")) {
                    String v = l.substring(c + 1).trim();
                    known = v.length() == basic.length() + 6 && v.substring(0, 6).equalsIgnoreCase("basic ") && v.substring(6).equals(basic);
                }
            }
            int colon = first.length > 1 ? first[1].lastIndexOf(':') : -1;
            if (!known || !first[0].equals("CONNECT") || colon < 1 || !first[1].substring(colon + 1).equals("443")) {
                say(in, "403 Not allowed");
                return;
            }
            out = connect(first[1].substring(0, colon));
            if (out == null) {
                say(in, "502 No connection");
                return;
            }
            in.setSoTimeout(0);
            in.setTcpNoDelay(true);
            out.setTcpNoDelay(true);
            say(in, "200 OK");
            final Socket far = out;
            start(new Runnable() { @Override public void run() { pump(in, far); } });
            pump(out, in);
        } catch (IOException | RuntimeException e) {
            // The engine sees the connection close and reports it in its own words.
        } finally {
            shut(in);
            shut(out);
        }
    }

    /** Tries every address of the website, since a phone network may only reach one kind. */
    private static Socket connect(String host) {
        try {
            for (InetAddress a : InetAddress.getAllByName(host)) {
                if (a.isLoopbackAddress() || a.isSiteLocalAddress() || a.isLinkLocalAddress() || a.isAnyLocalAddress()) continue;
                Socket s = new Socket();
                try {
                    s.connect(new InetSocketAddress(a, 443), 6000);
                    return s;
                } catch (IOException e) {
                    shut(s);
                }
            }
        } catch (IOException e) {
            return null;
        }
        return null;
    }

    private static String head(InputStream i) throws IOException {
        StringBuilder b = new StringBuilder();
        while (b.length() < 8192) {
            int c = i.read();
            if (c < 0) break;
            b.append((char) c);
            if (c == '\n' && b.length() > 3 && b.charAt(b.length() - 3) == '\n') return b.toString();
        }
        throw new IOException("no request");
    }

    private static void say(Socket s, String what) throws IOException {
        s.getOutputStream().write(("HTTP/1.1 " + what + "\r\n\r\n").getBytes(StandardCharsets.US_ASCII));
        s.getOutputStream().flush();
    }

    private static void pump(Socket from, Socket to) {
        byte[] b = new byte[32768];
        try {
            InputStream i = from.getInputStream();
            OutputStream o = to.getOutputStream();
            int n;
            while ((n = i.read(b)) >= 0) {
                o.write(b, 0, n);
                o.flush();
            }
            to.shutdownOutput();
        } catch (IOException e) {
            shut(from);
            shut(to);
        }
    }

    private static void shut(Socket s) {
        try {
            if (s != null) s.close();
        } catch (IOException e) {
            // Already closed.
        }
    }
}
