
goto_cleanup_asm.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<main>:
               	mov	x16, #0x0               // =0
               	cmp	w16, #0x1
               	b.eq	<addr>
               	cmp	w16, #0x2
               	b.eq	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x2d               // =45
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x30]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x62               // =98
               	strb	w3, [x1, x2]
               	ldrsw	x0, [x0, #0x30]
               	strb	wzr, [x1, x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x2e               // =46
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x30]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x61               // =97
               	strb	w3, [x1, x2]
               	ldrsw	x0, [x0, #0x30]
               	strb	wzr, [x1, x0]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x30]
               	add	x3, x1, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x7c               // =124
               	strb	w3, [x2, x1]
               	ldrsw	x1, [x0, #0x30]
               	mov	x0, #0x0                // =0
               	strb	w0, [x2, x1]
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldrb	w1, [x2, x0]
               	cbz	x1, <addr>
               	ldrb	w4, [x3, x0]
               	cmp	w1, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w1, [x2, x0]
               	cbnz	x1, <addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrb	w2, [x1, x0]
               	ldrb	w0, [x3, x0]
               	cmp	w2, w0
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x34]
               	add	x2, x2, #0x1
               	str	w2, [x0, #0x34]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x3, [x0, #0x38]
               	cbnz	w3, <addr>
               	str	w2, [x0, #0x38]
               	adrp	x0, <page>
               	str	wzr, [x0, #0x30]
               	strb	wzr, [x1]
               	mov	x16, #0x1               // =1
               	cmp	w16, #0x1
               	b.eq	<addr>
               	cmp	w16, #0x2
               	b.eq	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x2d               // =45
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x30]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x62               // =98
               	strb	w3, [x1, x2]
               	ldrsw	x0, [x0, #0x30]
               	strb	wzr, [x1, x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x2e               // =46
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x30]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x61               // =97
               	strb	w3, [x1, x2]
               	ldrsw	x0, [x0, #0x30]
               	strb	wzr, [x1, x0]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x30]
               	add	x3, x1, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x7c               // =124
               	strb	w3, [x2, x1]
               	ldrsw	x1, [x0, #0x30]
               	mov	x0, #0x0                // =0
               	strb	w0, [x2, x1]
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldrb	w1, [x2, x0]
               	cbz	x1, <addr>
               	ldrb	w4, [x3, x0]
               	cmp	w1, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w1, [x2, x0]
               	cbnz	x1, <addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrb	w2, [x1, x0]
               	ldrb	w0, [x3, x0]
               	cmp	w2, w0
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x34]
               	add	x2, x2, #0x1
               	str	w2, [x0, #0x34]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x3, [x0, #0x38]
               	cbnz	w3, <addr>
               	str	w2, [x0, #0x38]
               	adrp	x0, <page>
               	str	wzr, [x0, #0x30]
               	strb	wzr, [x1]
               	mov	x16, #0x2               // =2
               	cmp	w16, #0x1
               	b.eq	<addr>
               	cmp	w16, #0x2
               	b.eq	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x2d               // =45
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x30]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x62               // =98
               	strb	w3, [x1, x2]
               	ldrsw	x0, [x0, #0x30]
               	strb	wzr, [x1, x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x2e               // =46
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x30]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x61               // =97
               	strb	w3, [x1, x2]
               	ldrsw	x0, [x0, #0x30]
               	strb	wzr, [x1, x0]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x30]
               	add	x3, x1, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x7c               // =124
               	strb	w3, [x2, x1]
               	ldrsw	x1, [x0, #0x30]
               	mov	x0, #0x0                // =0
               	strb	w0, [x2, x1]
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldrb	w1, [x2, x0]
               	cbz	x1, <addr>
               	ldrb	w4, [x3, x0]
               	cmp	w1, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w1, [x2, x0]
               	cbnz	x1, <addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrb	w2, [x1, x0]
               	ldrb	w0, [x3, x0]
               	cmp	w2, w0
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x34]
               	add	x2, x2, #0x1
               	str	w2, [x0, #0x34]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x3, [x0, #0x38]
               	cbnz	w3, <addr>
               	str	w2, [x0, #0x38]
               	adrp	x0, <page>
               	str	wzr, [x0, #0x30]
               	strb	wzr, [x1]
               	mov	x0, #0x1                // =1
               	mov	x16, #0x1               // =1
               	cmp	w16, #0x1
               	b.eq	<addr>
               	mov	x0, #0x1f               // =31
               	cmp	w0, #0x1
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x34]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x34]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x38]
               	cbnz	w2, <addr>
               	str	w1, [x0, #0x38]
               	mov	x0, #0x0                // =0
               	mov	x16, #0x0               // =0
               	cmp	w16, #0x1
               	b.eq	<addr>
               	mov	x0, #0x1e               // =30
               	cmp	w0, #0x1e
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x34]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x34]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x38]
               	cbnz	w2, <addr>
               	str	w1, [x0, #0x38]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x38]
               	ret
               	b	<addr>
               	b	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x62               // =98
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x30]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x61               // =97
               	strb	w3, [x1, x2]
               	ldrsw	x0, [x0, #0x30]
               	strb	wzr, [x1, x0]
               	b	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x62               // =98
               	strb	w3, [x1, x2]
               	ldrsw	x0, [x0, #0x30]
               	strb	wzr, [x1, x0]
               	b	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x62               // =98
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x30]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x61               // =97
               	strb	w3, [x1, x2]
               	ldrsw	x0, [x0, #0x30]
               	strb	wzr, [x1, x0]
               	b	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x62               // =98
               	strb	w3, [x1, x2]
               	ldrsw	x0, [x0, #0x30]
               	strb	wzr, [x1, x0]
               	b	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x62               // =98
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x30]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x61               // =97
               	strb	w3, [x1, x2]
               	ldrsw	x0, [x0, #0x30]
               	strb	wzr, [x1, x0]
               	b	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x30]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x30]
               	mov	x3, #0x62               // =98
               	strb	w3, [x1, x2]
               	ldrsw	x0, [x0, #0x30]
               	strb	wzr, [x1, x0]
               	b	<addr>
