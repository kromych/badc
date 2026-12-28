
const_init_literal_suffix.aarch64:	file format elf64-littleaarch64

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
               	adrp	x16, <page>
               	ldr	d0, [x16]
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x17, #0x4880            // =18560
               	movk	x17, #0x7793, lsl #16
               	movk	x17, #0xe, lsl #32
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x17, #0x10000000000     // =1099511627776
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x17, #0x1a00            // =6656
               	movk	x17, #0x1871, lsl #16
               	movk	x17, #0x2, lsl #32
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	cmp	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	cbz	x0, <addr>
               	mov	x0, #0x5                // =5
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x17, #0x100000000       // =4294967296
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x17, #0x4880            // =18560
               	movk	x17, #0x7793, lsl #16
               	movk	x17, #0xe, lsl #32
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	mov	x17, #0x4880            // =18560
               	movk	x17, #0x7793, lsl #16
               	movk	x17, #0xe, lsl #32
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	ret
               	ldr	x0, [x0, #0x8]
               	mov	x17, #0x10000000000     // =1099511627776
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	mov	x17, #0x10000000000     // =1099511627776
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	ret
               	ldr	x1, [x0, #0x8]
               	mov	x17, #0x200000000       // =8589934592
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	ret
               	ldr	x0, [x0, #0x10]
               	cbz	x0, <addr>
               	mov	x0, #0xc                // =12
               	ret
               	adrp	x0, <page>
               	ldr	d1, [x0, #0x68]
               	adrp	x16, <page>
               	ldr	d2, [x16, #0x8]
               	fcmp	d1, d2
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	ret
               	adrp	x0, <page>
               	ldr	d1, [x0, #0x70]
               	fcmp	d1, d0
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	cmp	x0, #0x4
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	cmp	x0, #0xc
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	cmp	x0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x11               // =17
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x17, #0x4880            // =18560
               	movk	x17, #0x7793, lsl #16
               	movk	x17, #0xe, lsl #32
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x1e               // =30
               	cbz	w0, <addr>
               	ret
               	mov	x0, #0x0                // =0
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x17, #0x10000000000     // =1099511627776
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x1f               // =31
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	cbz	x0, <addr>
               	mov	x0, #0x20               // =32
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
