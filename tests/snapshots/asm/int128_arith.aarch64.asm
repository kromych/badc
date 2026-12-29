
int128_arith.aarch64:	file format elf64-littleaarch64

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
               	adrp	x0, <page>
               	ldr	x4, [x0, #0x18]
               	mov	x0, #0x0                // =0
               	adrp	x5, <page>
               	ldr	x1, [x5, #0x10]
               	orr	x2, x0, x1
               	adrp	x3, <page>
               	ldr	x1, [x3, #0x20]
               	sub	x1, x1, #0x1
               	cmn	x1, #0x1
               	cset	x6, lo
               	cbnz	x1, <addr>
               	cmp	w6, #0x1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	ldr	x7, [x3, #0x20]
               	cmp	x1, x7
               	cset	x8, lo
               	sub	x1, x1, x7
               	sub	x6, x6, x8
               	cmn	x1, #0x1
               	b.ne	<addr>
               	cbz	w6, <addr>
               	mov	x0, #0x2                // =2
               	ret
               	add	x1, x2, x2
               	cmp	x1, x2
               	cset	x6, lo
               	add	x7, x4, x4
               	add	x6, x7, x6
               	mov	x17, #0xccee            // =52462
               	movk	x17, #0x88aa, lsl #16
               	movk	x17, #0x4466, lsl #32
               	movk	x17, #0x22, lsl #48
               	cmp	x1, x17
               	b.ne	<addr>
               	mov	x17, #0xddfe            // =56830
               	movk	x17, #0x99bb, lsl #16
               	movk	x17, #0x5577, lsl #32
               	movk	x17, #0x1133, lsl #48
               	cmp	x6, x17
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ret
               	ldr	x7, [x3, #0x20]
               	cmp	x2, #0x0
               	cset	x1, ne
               	neg	x6, x2
               	sub	x7, x7, x4
               	sub	x8, x7, x1
               	mov	x17, #0x9989            // =39305
               	movk	x17, #0xbbaa, lsl #16
               	movk	x17, #0xddcc, lsl #32
               	movk	x17, #0xffee, lsl #48
               	cmp	x6, x17
               	b.ne	<addr>
               	mov	x17, #0x1101            // =4353
               	movk	x17, #0x3322, lsl #16
               	movk	x17, #0x5544, lsl #32
               	movk	x17, #0x7766, lsl #48
               	cmp	x8, x17
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ret
               	ldr	x7, [x3, #0x20]
               	cmp	x7, #0x0
               	cset	x8, ne
               	neg	x9, x7
               	neg	x8, x8
               	mov	x7, #-0x1               // =-1
               	cmp	x9, x7
               	b.ne	<addr>
               	cmp	w8, w7
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ret
               	neg	x7, x4
               	sub	x1, x7, x1
               	mov	x17, #0x9989            // =39305
               	movk	x17, #0xbbaa, lsl #16
               	movk	x17, #0xddcc, lsl #32
               	movk	x17, #0xffee, lsl #48
               	cmp	x6, x17
               	b.ne	<addr>
               	mov	x17, #0x1100            // =4352
               	movk	x17, #0x3322, lsl #16
               	movk	x17, #0x5544, lsl #32
               	movk	x17, #0x7766, lsl #48
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ret
               	mvn	x1, x2
               	mvn	x6, x4
               	mov	x17, #0x9988            // =39304
               	movk	x17, #0xbbaa, lsl #16
               	movk	x17, #0xddcc, lsl #32
               	movk	x17, #0xffee, lsl #48
               	cmp	x1, x17
               	b.ne	<addr>
               	mov	x17, #0x1100            // =4352
               	movk	x17, #0x3322, lsl #16
               	movk	x17, #0x5544, lsl #32
               	movk	x17, #0x7766, lsl #48
               	cmp	x6, x17
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ret
               	and	x1, x2, #0xffffffffffff0000
               	mov	x17, #0x44550000        // =1146421248
               	movk	x17, #0x2233, lsl #32
               	movk	x17, #0x11, lsl #48
               	cmp	x1, x17
               	b.ne	<addr>
               	ldr	x1, [x3, #0x20]
               	orr	x1, x4, x1, lsl #63
               	mov	x17, #0xeeff            // =61183
               	movk	x17, #0xccdd, lsl #16
               	movk	x17, #0xaabb, lsl #32
               	movk	x17, #0x8899, lsl #48
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	ret
               	orr	x1, x2, x4
               	cbz	x1, <addr>
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x20]
               	orr	x3, x0, x3
               	cbz	x3, <addr>
               	ldr	x3, [x1, #0x20]
               	add	x3, x2, x3
               	cmp	x3, x2
               	cset	x6, lo
               	add	x6, x4, x6
               	mov	x17, #0x6678            // =26232
               	movk	x17, #0x4455, lsl #16
               	movk	x17, #0x2233, lsl #32
               	movk	x17, #0x11, lsl #48
               	cmp	x3, x17
               	b.ne	<addr>
               	mov	x17, #0xeeff            // =61183
               	movk	x17, #0xccdd, lsl #16
               	movk	x17, #0xaabb, lsl #32
               	movk	x17, #0x8899, lsl #48
               	cmp	x6, x17
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	ret
               	ldr	x3, [x5, #0x10]
               	ldr	x6, [x1, #0x20]
               	ldr	x5, [x5, #0x10]
               	cmp	x3, x5
               	b.ne	<addr>
               	cmp	x6, #0x1
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	ret
               	orr	x3, x0, x2
               	mov	x2, #0x5576             // =21878
               	movk	x2, #0x1133, lsl #16
               	movk	x2, #0xccef, lsl #32
               	movk	x2, #0x88aa, lsl #48
               	add	x3, x4, x3
               	mov	x17, #0x5576            // =21878
               	movk	x17, #0x1133, lsl #16
               	movk	x17, #0xccef, lsl #32
               	movk	x17, #0x88aa, lsl #48
               	cmp	x3, x17
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	ret
               	ldr	x4, [x1, #0x20]
               	cmp	x2, x4
               	cset	x5, lo
               	sub	x2, x2, x4
               	sub	x3, x3, x5
               	and	x2, x2, #0xffffffffffffff00
               	mov	x17, #0x5               // =5
               	orr	x2, x2, x17
               	ldr	x1, [x1, #0x20]
               	eor	x1, x3, x1, lsl #63
               	mov	x17, #0x5505            // =21765
               	movk	x17, #0x1133, lsl #16
               	movk	x17, #0xccef, lsl #32
               	movk	x17, #0x88aa, lsl #48
               	cmp	x2, x17
               	b.ne	<addr>
               	mov	x17, #0x5576            // =21878
               	movk	x17, #0x1133, lsl #16
               	movk	x17, #0xccef, lsl #32
               	movk	x17, #0x8aa, lsl #48
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	ret
               	ret
               	mov	x0, #0xb                // =11
               	ret
               	mov	x0, #0x8                // =8
               	ret
