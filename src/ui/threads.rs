use gpui::{
    component::{
        IndexPath,
        list::{ListDelegate, ListItem, ListState},
        tooltip::Tooltip,
    },
    *,
};

pub(super) struct ThreadRows(pub Vec<String>);

impl ListDelegate for ThreadRows {
    type Item = ListItem;

    fn items_count(&self, _: usize, _: &App) -> usize {
        self.0.len()
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let title = SharedString::from(self.0.get(ix.row)?.clone());
        // Virtual rows have equal heights. Keep the full title available on hover.
        Some(
            ListItem::new(ix).child(
                div()
                    .id(("thread-title", ix.row))
                    .w_full()
                    .truncate()
                    .child(title.clone())
                    .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx)),
            ),
        )
    }

    fn item_accessibility_label(&self, ix: IndexPath, _: &App) -> Option<SharedString> {
        self.0.get(ix.row).cloned().map(Into::into)
    }

    fn set_selected_index(
        &mut self,
        _: Option<IndexPath>,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) {
        // Thread status is read-only.
    }
}
