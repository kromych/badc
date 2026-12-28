
zero_fill_narrow_member_guard.aarch64:	file format elf64-littleaarch64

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
               	adrp	x5, <page>
               	mov	x0, #0x2                // =2
               	str	w0, [x5, #0x20]
               	adrp	x3, <page>
               	mov	x1, #0x7                // =7
               	str	w1, [x3, #0x24]
               	adrp	x2, <page>
               	mov	x1, #0x0                // =0
               	str	w1, [x2, #0x2c]
               	ldr	w6, [x5, #0x20]
               	mov	x4, x1
               	cbz	w0, <addr>
               	ldrsw	x4, [x2, #0x2c]
               	add	x4, x4, #0x1
               	str	w4, [x2, #0x2c]
               	ldrsw	x4, [x3, #0x24]
               	cmp	w0, #0x2
               	b.lo	<addr>
               	ldr	w0, [x5, #0x20]
               	tbnz	w0, #0x0, <addr>
               	ldr	w0, [x5, #0x20]
               	cmp	w0, w6
               	b.ne	<addr>
               	mov	x0, x1
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, x1
               	cmp	w4, #0x7
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	adrp	x2, <page>
               	ldrsw	x0, [x2, #0x2c]
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ret
               	adrp	x3, <page>
               	mov	x0, #0x3                // =3
               	str	w0, [x3, #0x20]
               	adrp	x4, <page>
               	mov	x0, #0x9                // =9
               	str	w0, [x4, #0x24]
               	mov	x1, #0x0                // =0
               	str	w1, [x2, #0x2c]
               	mov	x0, #0x2                // =2
               	ldr	w6, [x3, #0x20]
               	mov	x5, x1
               	cbz	w0, <addr>
               	ldrsw	x5, [x2, #0x2c]
               	add	x5, x5, #0x1
               	str	w5, [x2, #0x2c]
               	ldrsw	x5, [x4, #0x24]
               	cmp	w0, #0x2
               	b.lo	<addr>
               	ldr	w0, [x3, #0x20]
               	tbnz	w0, #0x0, <addr>
               	ldr	w0, [x3, #0x20]
               	cmp	w0, w6
               	b.ne	<addr>
               	mov	x0, x1
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x0, x1
               	cmp	w5, #0x9
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x2c]
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x28]
               	cbz	w0, <addr>
               	mov	x0, #0x5                // =5
               	ret
               	mov	x0, #0x0                // =0
               	ret
