
goto_cleanup_scopes.aarch64:	file format elf64-littleaarch64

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

<exits>:
               	mov	x3, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x1, <page>
               	mov	x4, x3
               	b	<addr>
               	add	x4, x4, #0x1
               	cmp	w4, #0x2
               	b.ge	<addr>
               	cbz	w0, <addr>
               	cmp	w0, #0x1
               	b.eq	<addr>
               	cmp	w0, #0x2
               	b.ne	<addr>
               	cbnz	w4, <addr>
               	ldrsw	x5, [x1, #0x70]
               	add	x6, x5, #0x1
               	str	w6, [x1, #0x70]
               	mov	x6, #0x64               // =100
               	strb	w6, [x2, x5]
               	ldrsw	x5, [x1, #0x70]
               	strb	w3, [x2, x5]
               	ldrsw	x5, [x1, #0x70]
               	add	x6, x5, #0x1
               	str	w6, [x1, #0x70]
               	mov	x6, #0x63               // =99
               	strb	w6, [x2, x5]
               	ldrsw	x5, [x1, #0x70]
               	strb	w3, [x2, x5]
               	ldrsw	x5, [x1, #0x70]
               	add	x6, x5, #0x1
               	str	w6, [x1, #0x70]
               	mov	x6, #0x62               // =98
               	strb	w6, [x2, x5]
               	ldrsw	x5, [x1, #0x70]
               	strb	w3, [x2, x5]
               	ldrsw	x5, [x1, #0x70]
               	add	x6, x5, #0x1
               	str	w6, [x1, #0x70]
               	mov	x6, #0x61               // =97
               	strb	w6, [x2, x5]
               	ldrsw	x5, [x1, #0x70]
               	strb	w3, [x2, x5]
               	b	<addr>
               	cmp	w0, #0x3
               	b.eq	<addr>
               	ldrsw	x5, [x1, #0x70]
               	add	x6, x5, #0x1
               	str	w6, [x1, #0x70]
               	mov	x6, #0x64               // =100
               	strb	w6, [x2, x5]
               	ldrsw	x5, [x1, #0x70]
               	strb	w3, [x2, x5]
               	ldrsw	x5, [x1, #0x70]
               	add	x6, x5, #0x1
               	str	w6, [x1, #0x70]
               	mov	x6, #0x63               // =99
               	strb	w6, [x2, x5]
               	ldrsw	x5, [x1, #0x70]
               	strb	w3, [x2, x5]
               	ldrsw	x5, [x1, #0x70]
               	add	x6, x5, #0x1
               	str	w6, [x1, #0x70]
               	mov	x6, #0x2e               // =46
               	strb	w6, [x2, x5]
               	ldrsw	x5, [x1, #0x70]
               	strb	w3, [x2, x5]
               	ldrsw	x5, [x1, #0x70]
               	add	x6, x5, #0x1
               	str	w6, [x1, #0x70]
               	mov	x6, #0x62               // =98
               	strb	w6, [x2, x5]
               	ldrsw	x5, [x1, #0x70]
               	strb	w3, [x2, x5]
               	ldrsw	x5, [x1, #0x70]
               	add	x6, x5, #0x1
               	str	w6, [x1, #0x70]
               	mov	x6, #0x61               // =97
               	strb	w6, [x2, x5]
               	ldrsw	x5, [x1, #0x70]
               	strb	w3, [x2, x5]
               	b	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x70]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x70]
               	mov	x3, #0x64               // =100
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x70]
               	mov	x3, #0x63               // =99
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x70]
               	mov	x3, #0x62               // =98
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x70]
               	mov	x3, #0x61               // =97
               	strb	w3, [x1, x2]
               	ldrsw	x0, [x0, #0x70]
               	strb	wzr, [x1, x0]
               	mov	x0, #0x1                // =1
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x70]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x70]
               	mov	x3, #0x64               // =100
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x70]
               	mov	x3, #0x63               // =99
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x70]
               	mov	x3, #0x62               // =98
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x70]
               	mov	x3, #0x61               // =97
               	strb	w3, [x1, x2]
               	ldrsw	x0, [x0, #0x70]
               	strb	wzr, [x1, x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x70]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x70]
               	mov	x3, #0x7c               // =124
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	mov	x0, #0x0                // =0
               	strb	w0, [x1, x2]
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x70]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x70]
               	mov	x3, #0x64               // =100
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x70]
               	mov	x3, #0x63               // =99
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x70]
               	mov	x3, #0x62               // =98
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x70]
               	mov	x3, #0x61               // =97
               	strb	w3, [x1, x2]
               	ldrsw	x0, [x0, #0x70]
               	strb	wzr, [x1, x0]
               	b	<addr>

<computed>:
               	cbz	w0, <addr>
               	adr	x2, <addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	ldrsw	x3, [x0, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x0, #0x70]
               	mov	x4, #0x62               // =98
               	strb	w4, [x1, x3]
               	ldrsw	x3, [x0, #0x70]
               	strb	wzr, [x1, x3]
               	ldrsw	x3, [x0, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x0, #0x70]
               	mov	x4, #0x61               // =97
               	strb	w4, [x1, x3]
               	ldrsw	x3, [x0, #0x70]
               	strb	wzr, [x1, x3]
               	br	x2
               	ldrsw	x2, [x0, #0x70]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x70]
               	mov	x3, #0x7c               // =124
               	strb	w3, [x1, x2]
               	ldrsw	x0, [x0, #0x70]
               	strb	wzr, [x1, x0]
               	ret
               	ldrsw	x2, [x0, #0x70]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x70]
               	mov	x3, #0x21               // =33
               	strb	w3, [x1, x2]
               	ldrsw	x0, [x0, #0x70]
               	strb	wzr, [x1, x0]
               	ret
               	adr	x2, <addr>
               	b	<addr>

<dispatch>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x3, #0x0                // =0
               	add	x5, sp, #0x8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x5]
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	adrp	x0, <page>
               	ldr	x2, [x1, #0x8]
               	mov	x1, x3
               	br	x2
               	ldrsw	x2, [x0, #0x70]
               	add	x7, x2, #0x1
               	str	w7, [x0, #0x70]
               	mov	x7, #0x78               // =120
               	strb	w7, [x4, x2]
               	ldrsw	x2, [x0, #0x70]
               	strb	w3, [x4, x2]
               	add	x1, x1, #0x1
               	ldrb	w2, [x6, x1]
               	ldr	x2, [x5, x2, lsl #3]
               	br	x2
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x70]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x70]
               	mov	x3, #0x7c               // =124
               	strb	w3, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	strb	wzr, [x1, x2]
               	ldrsw	x2, [x0, #0x70]
               	add	x3, x2, #0x1
               	str	w3, [x0, #0x70]
               	mov	x3, #0x61               // =97
               	strb	w3, [x1, x2]
               	ldrsw	x0, [x0, #0x70]
               	strb	wzr, [x1, x0]
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	str	x20, [sp, #-0x50]!
               	stp	x29, x30, [sp, #0x40]
               	add	x29, sp, #0x40
               	mov	x1, #0x0                // =0
               	adrp	x0, <page>
               	str	w1, [x0, #0x80]
               	adrp	x2, <page>
               	str	w1, [x2, #0x7c]
               	ldrsw	x3, [x0, #0x80]
               	add	x3, x3, #0x1
               	str	w3, [x0, #0x80]
               	cmp	w3, #0x1
               	cset	x3, eq
               	ldrsw	x4, [x2, #0x7c]
               	cmp	w4, #0x0
               	csel	x5, x1, x3, ne
               	adrp	x3, <page>
               	ldrsw	x4, [x3, #0x74]
               	add	x4, x4, #0x1
               	str	w4, [x3, #0x74]
               	cbnz	w5, <addr>
               	adrp	x5, <page>
               	ldrsw	x6, [x5, #0x78]
               	cbnz	w6, <addr>
               	str	w4, [x5, #0x78]
               	str	w1, [x0, #0x80]
               	str	w1, [x2, #0x7c]
               	ldrsw	x4, [x0, #0x80]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x80]
               	str	w1, [x2, #0x7c]
               	ldrsw	x4, [x0, #0x80]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x80]
               	ldrsw	x4, [x2, #0x7c]
               	cbnz	w4, <addr>
               	ldrsw	x4, [x0, #0x80]
               	cmp	w4, #0x2
               	cset	x4, eq
               	ldrsw	x5, [x3, #0x74]
               	add	x5, x5, #0x1
               	str	w5, [x3, #0x74]
               	cbnz	w4, <addr>
               	adrp	x4, <page>
               	ldrsw	x6, [x4, #0x78]
               	cbnz	w6, <addr>
               	str	w5, [x4, #0x78]
               	str	w1, [x0, #0x80]
               	str	w1, [x2, #0x7c]
               	ldrsw	x4, [x0, #0x80]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x80]
               	str	w1, [x2, #0x7c]
               	ldrsw	x4, [x0, #0x80]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x80]
               	str	w1, [x2, #0x7c]
               	ldrsw	x4, [x0, #0x80]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x80]
               	ldrsw	x4, [x2, #0x7c]
               	cbnz	w4, <addr>
               	ldrsw	x4, [x0, #0x80]
               	cmp	w4, #0x3
               	cset	x4, eq
               	ldrsw	x5, [x3, #0x74]
               	add	x5, x5, #0x1
               	str	w5, [x3, #0x74]
               	cbnz	w4, <addr>
               	adrp	x4, <page>
               	ldrsw	x6, [x4, #0x78]
               	cbnz	w6, <addr>
               	str	w5, [x4, #0x78]
               	str	w1, [x0, #0x80]
               	str	w1, [x2, #0x7c]
               	ldrsw	x4, [x0, #0x80]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x80]
               	ldrsw	x2, [x2, #0x7c]
               	cbnz	w2, <addr>
               	ldrsw	x0, [x0, #0x80]
               	cmp	w0, #0x1
               	cset	x0, eq
               	ldrsw	x2, [x3, #0x74]
               	add	x2, x2, #0x1
               	str	w2, [x3, #0x74]
               	cbnz	w0, <addr>
               	adrp	x0, <page>
               	ldrsw	x3, [x0, #0x78]
               	cbnz	w3, <addr>
               	str	w2, [x0, #0x78]
               	mov	x0, x1
               	bl	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x0, #0x0                // =0
               	ldrb	w1, [x3, x0]
               	cbz	x1, <addr>
               	ldrb	w4, [x2, x0]
               	cmp	w1, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w1, [x3, x0]
               	cbnz	x1, <addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	ldrb	w1, [x20, x0]
               	ldrb	w0, [x2, x0]
               	cmp	w1, w0
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x74]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x74]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x78]
               	cbnz	w2, <addr>
               	str	w1, [x0, #0x78]
               	adrp	x0, <page>
               	str	wzr, [x0, #0x70]
               	strb	wzr, [x20]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	ldrb	w1, [x20, x0]
               	cbz	x1, <addr>
               	ldrb	w3, [x2, x0]
               	cmp	w1, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w1, [x20, x0]
               	cbnz	x1, <addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	ldrb	w1, [x20, x0]
               	ldrb	w0, [x2, x0]
               	cmp	w1, w0
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x74]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x74]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x78]
               	cbnz	w2, <addr>
               	str	w1, [x0, #0x78]
               	adrp	x0, <page>
               	str	wzr, [x0, #0x70]
               	strb	wzr, [x20]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	ldrb	w1, [x20, x0]
               	cbz	x1, <addr>
               	ldrb	w3, [x2, x0]
               	cmp	w1, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w1, [x20, x0]
               	cbnz	x1, <addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	ldrb	w1, [x20, x0]
               	ldrb	w0, [x2, x0]
               	cmp	w1, w0
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x74]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x74]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x78]
               	cbnz	w2, <addr>
               	str	w1, [x0, #0x78]
               	adrp	x0, <page>
               	str	wzr, [x0, #0x70]
               	strb	wzr, [x20]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	cmp	w0, #0x1
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x74]
               	add	x2, x2, #0x1
               	str	w2, [x0, #0x74]
               	b.eq	<addr>
               	adrp	x1, <page>
               	ldrsw	x2, [x1, #0x78]
               	cbnz	w2, <addr>
               	ldrsw	x0, [x0, #0x74]
               	str	w0, [x1, #0x78]
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	ldrb	w1, [x20, x0]
               	cbz	x1, <addr>
               	ldrb	w3, [x2, x0]
               	cmp	w1, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w1, [x20, x0]
               	cbnz	x1, <addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	ldrb	w1, [x20, x0]
               	ldrb	w0, [x2, x0]
               	cmp	w1, w0
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x74]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x74]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x78]
               	cbnz	w2, <addr>
               	str	w1, [x0, #0x78]
               	adrp	x0, <page>
               	str	wzr, [x0, #0x70]
               	strb	wzr, [x20]
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	ldrb	w1, [x20, x0]
               	cbz	x1, <addr>
               	ldrb	w3, [x2, x0]
               	cmp	w1, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w1, [x20, x0]
               	cbnz	x1, <addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrb	w3, [x1, x0]
               	ldrb	w0, [x2, x0]
               	cmp	w3, w0
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x74]
               	add	x2, x2, #0x1
               	str	w2, [x0, #0x74]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x3, [x0, #0x78]
               	cbnz	w3, <addr>
               	str	w2, [x0, #0x78]
               	adrp	x2, <page>
               	mov	x0, #0x0                // =0
               	str	w0, [x2, #0x70]
               	strb	w0, [x1]
               	ldrsw	x3, [x2, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x2, #0x70]
               	mov	x4, #0x63               // =99
               	strb	w4, [x1, x3]
               	ldrsw	x3, [x2, #0x70]
               	strb	w0, [x1, x3]
               	ldrsw	x3, [x2, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x2, #0x70]
               	mov	x4, #0x62               // =98
               	strb	w4, [x1, x3]
               	ldrsw	x3, [x2, #0x70]
               	strb	w0, [x1, x3]
               	ldrsw	x3, [x2, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x2, #0x70]
               	mov	x4, #0x61               // =97
               	strb	w4, [x1, x3]
               	ldrsw	x3, [x2, #0x70]
               	strb	w0, [x1, x3]
               	ldrsw	x3, [x2, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x2, #0x70]
               	mov	x4, #0x7c               // =124
               	strb	w4, [x1, x3]
               	ldrsw	x2, [x2, #0x70]
               	strb	w0, [x1, x2]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	ldrb	w2, [x1, x0]
               	cbz	x2, <addr>
               	ldrb	w4, [x3, x0]
               	cmp	w2, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w2, [x1, x0]
               	cbnz	x2, <addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrb	w2, [x1, x0]
               	ldrb	w0, [x3, x0]
               	cmp	w2, w0
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x74]
               	add	x2, x2, #0x1
               	str	w2, [x0, #0x74]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x3, [x0, #0x78]
               	cbnz	w3, <addr>
               	str	w2, [x0, #0x78]
               	adrp	x2, <page>
               	mov	x0, #0x0                // =0
               	str	w0, [x2, #0x70]
               	strb	w0, [x1]
               	ldrsw	x3, [x2, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x2, #0x70]
               	mov	x4, #0x64               // =100
               	strb	w4, [x1, x3]
               	ldrsw	x3, [x2, #0x70]
               	strb	w0, [x1, x3]
               	ldrsw	x3, [x2, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x2, #0x70]
               	mov	x4, #0x63               // =99
               	strb	w4, [x1, x3]
               	ldrsw	x3, [x2, #0x70]
               	strb	w0, [x1, x3]
               	ldrsw	x3, [x2, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x2, #0x70]
               	mov	x4, #0x62               // =98
               	strb	w4, [x1, x3]
               	ldrsw	x3, [x2, #0x70]
               	strb	w0, [x1, x3]
               	ldrsw	x3, [x2, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x2, #0x70]
               	mov	x4, #0x61               // =97
               	strb	w4, [x1, x3]
               	ldrsw	x3, [x2, #0x70]
               	strb	w0, [x1, x3]
               	ldrsw	x3, [x2, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x2, #0x70]
               	mov	x4, #0x7c               // =124
               	strb	w4, [x1, x3]
               	ldrsw	x2, [x2, #0x70]
               	strb	w0, [x1, x2]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	ldrb	w2, [x1, x0]
               	cbz	x2, <addr>
               	ldrb	w4, [x3, x0]
               	cmp	w2, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w2, [x1, x0]
               	cbnz	x2, <addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldrb	w1, [x2, x0]
               	ldrb	w0, [x3, x0]
               	cmp	w1, w0
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x74]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x74]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x3, [x0, #0x78]
               	cbnz	w3, <addr>
               	str	w1, [x0, #0x78]
               	adrp	x1, <page>
               	mov	x0, #0x0                // =0
               	str	w0, [x1, #0x70]
               	strb	w0, [x2]
               	ldrsw	x3, [x1, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x1, #0x70]
               	mov	x4, #0x79               // =121
               	strb	w4, [x2, x3]
               	ldrsw	x3, [x1, #0x70]
               	strb	w0, [x2, x3]
               	ldrsw	x3, [x1, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x1, #0x70]
               	mov	x4, #0x7c               // =124
               	strb	w4, [x2, x3]
               	ldrsw	x3, [x1, #0x70]
               	strb	w0, [x2, x3]
               	ldrsw	x3, [x1, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x1, #0x70]
               	mov	x4, #0x78               // =120
               	strb	w4, [x2, x3]
               	ldrsw	x1, [x1, #0x70]
               	strb	w0, [x2, x1]
               	adrp	x3, <addr>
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
               	ldrsw	x2, [x0, #0x74]
               	add	x2, x2, #0x1
               	str	w2, [x0, #0x74]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x3, [x0, #0x78]
               	cbnz	w3, <addr>
               	str	w2, [x0, #0x78]
               	adrp	x2, <page>
               	mov	x0, #0x0                // =0
               	str	w0, [x2, #0x70]
               	strb	w0, [x1]
               	ldrsw	x4, [x2, #0x70]
               	add	x3, x4, #0x1
               	str	w3, [x2, #0x70]
               	mov	x3, #0x61               // =97
               	strb	w3, [x1, x4]
               	ldrsw	x4, [x2, #0x70]
               	strb	w0, [x1, x4]
               	ldrsw	x4, [x2, #0x70]
               	add	x5, x4, #0x1
               	str	w5, [x2, #0x70]
               	strb	w3, [x1, x4]
               	ldrsw	x4, [x2, #0x70]
               	strb	w0, [x1, x4]
               	ldrsw	x4, [x2, #0x70]
               	add	x5, x4, #0x1
               	str	w5, [x2, #0x70]
               	strb	w3, [x1, x4]
               	ldrsw	x3, [x2, #0x70]
               	strb	w0, [x1, x3]
               	ldrsw	x3, [x2, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x2, #0x70]
               	mov	x4, #0x7c               // =124
               	strb	w4, [x1, x3]
               	ldrsw	x2, [x2, #0x70]
               	strb	w0, [x1, x2]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	ldrb	w2, [x1, x0]
               	cbz	x2, <addr>
               	ldrb	w4, [x3, x0]
               	cmp	w2, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w2, [x1, x0]
               	cbnz	x2, <addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldrb	w1, [x2, x0]
               	ldrb	w0, [x3, x0]
               	cmp	w1, w0
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x74]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x74]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x3, [x0, #0x78]
               	cbnz	w3, <addr>
               	str	w1, [x0, #0x78]
               	adrp	x1, <page>
               	mov	x0, #0x0                // =0
               	str	w0, [x1, #0x70]
               	strb	w0, [x2]
               	ldrsw	x3, [x1, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x1, #0x70]
               	mov	x4, #0x61               // =97
               	strb	w4, [x2, x3]
               	ldrsw	x3, [x1, #0x70]
               	strb	w0, [x2, x3]
               	ldrsw	x3, [x1, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x1, #0x70]
               	mov	x4, #0x7c               // =124
               	strb	w4, [x2, x3]
               	ldrsw	x1, [x1, #0x70]
               	strb	w0, [x2, x1]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	ldrb	w1, [x2, x0]
               	cbz	x1, <addr>
               	ldrb	w4, [x3, x0]
               	cmp	w1, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w1, [x2, x0]
               	cbnz	x1, <addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldrb	w1, [x2, x0]
               	ldrb	w0, [x3, x0]
               	cmp	w1, w0
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x74]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x74]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x3, [x0, #0x78]
               	cbnz	w3, <addr>
               	str	w1, [x0, #0x78]
               	adrp	x1, <page>
               	mov	x0, #0x0                // =0
               	str	w0, [x1, #0x70]
               	strb	w0, [x2]
               	ldrsw	x3, [x1, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x1, #0x70]
               	mov	x4, #0x2d               // =45
               	strb	w4, [x2, x3]
               	ldrsw	x3, [x1, #0x70]
               	strb	w0, [x2, x3]
               	ldrsw	x3, [x1, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x1, #0x70]
               	mov	x4, #0x62               // =98
               	strb	w4, [x2, x3]
               	ldrsw	x3, [x1, #0x70]
               	strb	w0, [x2, x3]
               	ldrsw	x3, [x1, #0x70]
               	add	x4, x3, #0x1
               	str	w4, [x1, #0x70]
               	mov	x4, #0x7c               // =124
               	strb	w4, [x2, x3]
               	ldrsw	x1, [x1, #0x70]
               	strb	w0, [x2, x1]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	ldrb	w1, [x2, x0]
               	cbz	x1, <addr>
               	ldrb	w4, [x3, x0]
               	cmp	w1, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w1, [x2, x0]
               	cbnz	x1, <addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	ldrb	w1, [x20, x0]
               	ldrb	w0, [x3, x0]
               	cmp	w1, w0
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x74]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x74]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x78]
               	cbnz	w2, <addr>
               	str	w1, [x0, #0x78]
               	adrp	x0, <page>
               	str	wzr, [x0, #0x70]
               	strb	wzr, [x20]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	ldrb	w1, [x20, x0]
               	cbz	x1, <addr>
               	ldrb	w3, [x2, x0]
               	cmp	w1, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w1, [x20, x0]
               	cbnz	x1, <addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	ldrb	w1, [x20, x0]
               	ldrb	w0, [x2, x0]
               	cmp	w1, w0
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x74]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x74]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x78]
               	cbnz	w2, <addr>
               	str	w1, [x0, #0x78]
               	adrp	x1, <page>
               	mov	x0, #0x0                // =0
               	str	w0, [x1, #0x70]
               	strb	w0, [x20]
               	bl	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	ldrb	w1, [x20, x0]
               	cbz	x1, <addr>
               	ldrb	w3, [x2, x0]
               	cmp	w1, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w1, [x20, x0]
               	cbnz	x1, <addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	ldrb	w1, [x20, x0]
               	ldrb	w0, [x2, x0]
               	cmp	w1, w0
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x74]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x74]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x78]
               	cbnz	w2, <addr>
               	str	w1, [x0, #0x78]
               	adrp	x0, <page>
               	str	wzr, [x0, #0x70]
               	strb	wzr, [x20]
               	bl	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	ldrb	w1, [x20, x0]
               	cbz	x1, <addr>
               	ldrb	w3, [x2, x0]
               	cmp	w1, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w1, [x20, x0]
               	cbnz	x1, <addr>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldrb	w1, [x3, x0]
               	ldrb	w0, [x2, x0]
               	cmp	w1, w0
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x74]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x74]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x78]
               	cbnz	w2, <addr>
               	str	w1, [x0, #0x78]
               	adrp	x0, <page>
               	mov	x1, #0x0                // =0
               	str	w1, [x0, #0x70]
               	strb	w1, [x3]
               	mov	x7, #0x64               // =100
               	adrp	x8, <addr>
               	add	x8, x8, <lo12>
               	adrp	x12, <addr>
               	add	x12, x12, <lo12>
               	adrp	x5, <page>
               	adrp	x10, <page>
               	adrp	x4, <page>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x11, sp, #0x20
               	add	x6, sp, #0x30
               	b	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x5
               	b.ge	<addr>
               	mov	x2, #0x0                // =0
               	str	w2, [x4, #0x84]
               	ldrsw	x3, [x0]
               	cbnz	x3, <addr>
               	mov	x3, #0x1                // =1
               	str	w3, [x0]
               	ldrsw	x3, [x0, #0x4]
               	add	x3, x3, #0x1
               	str	w3, [x0, #0x4]
               	cbnz	w1, <addr>
               	str	w2, [x0]
               	mov	x3, x2
               	ldrsw	x9, [x0]
               	madd	x3, x9, x7, x3
               	ldrsw	x9, [x8, x1, lsl #2]
               	cmp	w3, w9
               	b.ne	<addr>
               	ldrsw	x2, [x4, #0x84]
               	ldrsw	x3, [x12, x1, lsl #2]
               	cmp	w2, w3
               	cset	x2, eq
               	ldrsw	x3, [x5, #0x74]
               	add	x3, x3, #0x1
               	str	w3, [x5, #0x74]
               	cbnz	w2, <addr>
               	ldrsw	x2, [x10, #0x78]
               	cbnz	w2, <addr>
               	str	w3, [x10, #0x78]
               	b	<addr>
               	mov	x3, #0x1                // =1
               	str	w2, [x0]
               	str	w3, [x0]
               	ldrsw	x9, [x0, #0x4]
               	add	x9, x9, #0x1
               	str	w9, [x0, #0x4]
               	cmp	w1, #0x1
               	b.ne	<addr>
               	cbz	x6, <addr>
               	ldrsw	x9, [x4, #0x84]
               	add	x9, x9, #0x1
               	str	w9, [x4, #0x84]
               	ldrsw	x9, [x0]
               	cbz	w9, <addr>
               	str	w2, [x0]
               	b	<addr>
               	cmp	w1, #0x2
               	b.ne	<addr>
               	cbz	x11, <addr>
               	ldrsw	x9, [x4, #0x84]
               	add	x9, x9, #0x1
               	str	w9, [x4, #0x84]
               	cbz	x6, <addr>
               	ldrsw	x9, [x4, #0x84]
               	add	x9, x9, #0x1
               	str	w9, [x4, #0x84]
               	ldrsw	x9, [x0]
               	cbz	w9, <addr>
               	str	w2, [x0]
               	b	<addr>
               	mov	x3, #0x2                // =2
               	cbz	x11, <addr>
               	ldrsw	x9, [x4, #0x84]
               	add	x9, x9, #0x1
               	str	w9, [x4, #0x84]
               	cbz	x6, <addr>
               	ldrsw	x9, [x4, #0x84]
               	add	x9, x9, #0x1
               	str	w9, [x4, #0x84]
               	ldrsw	x9, [x0]
               	cbz	w9, <addr>
               	str	w2, [x0]
               	cmp	w1, #0x3
               	b.eq	<addr>
               	mov	x3, #0x3                // =3
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrsw	x0, [x0, #0x4]
               	cmp	w0, #0x9
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x74]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x74]
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x2, [x0, #0x78]
               	cbnz	w2, <addr>
               	str	w1, [x0, #0x78]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x78]
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x20, [sp], #0x50
               	ret
               	mov	x0, x1
               	b	<addr>
               	mov	x4, x1
               	b	<addr>
               	mov	x4, x1
               	b	<addr>
               	bl	<addr>
               	brk	#0x1
               	bl	<addr>
               	brk	#0x1
               	bl	<addr>
               	brk	#0x1
               	bl	<addr>
               	brk	#0x1
