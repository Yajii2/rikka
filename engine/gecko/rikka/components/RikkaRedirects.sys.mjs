/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

const lazy = {};

ChromeUtils.defineESModuleGetters(lazy, {
  EventDispatcher: "resource://gre/modules/Messaging.sys.mjs",
  LoadURIDelegate: "resource://gre/modules/LoadURIDelegate.sys.mjs",
  viewOfLoad: "resource://gre/modules/RikkaView.sys.mjs",
});

function offeredView(channel, flags) {
  if (flags & Ci.nsIChannelEventSink.REDIRECT_INTERNAL) {
    return null;
  }
  if (channel.loadInfo.externalContentPolicyType !== Ci.nsIContentPolicy.TYPE_DOCUMENT) {
    return null;
  }
  return lazy.viewOfLoad(channel.loadInfo);
}

export class RikkaRedirects {
  QueryInterface = ChromeUtils.generateQI(["nsIChannelEventSink"]);

  asyncOnChannelRedirect(oldChannel, newChannel, flags, callback) {
    const window = offeredView(newChannel, flags);
    if (!window) {
      callback.onRedirectVerifyCallback(Cr.NS_OK);
      return;
    }
    lazy.LoadURIDelegate.load(
      window,
      lazy.EventDispatcher.for(window),
      newChannel.URI,
      Ci.nsIBrowserDOMWindow.OPEN_CURRENTWINDOW,
      Ci.nsIWebNavigation.LOAD_FLAGS_IS_REDIRECT,
      null
    ).then(
      handled => callback.onRedirectVerifyCallback(handled ? Cr.NS_ERROR_ABORT : Cr.NS_OK),
      () => callback.onRedirectVerifyCallback(Cr.NS_OK)
    );
  }
}
