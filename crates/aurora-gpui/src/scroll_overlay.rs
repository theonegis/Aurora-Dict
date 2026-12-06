use gpui::*;

/// Deferred overlays paint outside their ancestor's mask. Restore the page's
/// vertical viewport for both hit testing and painting, retaining horizontal
/// room for the search field's focus halo.
pub(crate) fn scroll_overlay(viewport: &ScrollHandle, child: impl IntoElement) -> ScrollOverlay {
    ScrollOverlay {
        viewport: viewport.clone(),
        child: child.into_any_element(),
    }
}

pub(crate) struct ScrollOverlay {
    viewport: ScrollHandle,
    child: AnyElement,
}

impl IntoElement for ScrollOverlay {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for ScrollOverlay {
    type RequestLayoutState = ();
    type PrepaintState = ContentMask<Pixels>;

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let viewport = self.viewport.bounds();
        let inherited = window.content_mask().bounds;
        let mask = ContentMask {
            bounds: Bounds {
                origin: point(inherited.left(), viewport.top()),
                size: size(inherited.size.width, viewport.size.height),
            },
        };
        window.with_content_mask(Some(mask.clone()), |window| {
            self.child.prepaint(window, cx);
        });
        mask
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        mask: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_content_mask(Some(mask.clone()), |window| self.child.paint(window, cx));
    }
}
