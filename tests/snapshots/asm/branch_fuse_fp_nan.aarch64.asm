
branch_fuse_fp_nan.aarch64:	file format elf64-littleaarch64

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
               	ldr	d0, [x0, #0x30]
               	ldr	d1, [x0, #0x30]
               	fdiv	d0, d0, d1
               	adrp	x0, <page>
               	ldr	d1, [x0, #0x10]
               	adrp	x0, <page>
               	ldr	s2, [x0, #0x38]
               	ldr	s3, [x0, #0x38]
               	fdiv	s2, s2, s3
               	adrp	x0, <page>
               	ldr	s3, [x0, #0x18]
               	fcmpe	d0, d1
               	b.pl	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	fcmpe	d0, d1
               	b.le	<addr>
               	mov	x0, #0x2                // =2
               	ret
               	fcmpe	d0, d1
               	b.hi	<addr>
               	mov	x0, #0x3                // =3
               	ret
               	fcmpe	d0, d1
               	b.lt	<addr>
               	mov	x0, #0x4                // =4
               	ret
               	fcmp	d0, d1
               	b.ne	<addr>
               	mov	x0, #0x5                // =5
               	ret
               	fcmp	d0, d0
               	b.ne	<addr>
               	mov	x0, #0x6                // =6
               	ret
               	fcmp	d0, d1
               	b.eq	<addr>
               	fcmp	d0, d0
               	b.eq	<addr>
               	fcmpe	d1, d0
               	b.pl	<addr>
               	mov	x0, #0x9                // =9
               	ret
               	fcmpe	d1, d0
               	b.le	<addr>
               	mov	x0, #0xa                // =10
               	ret
               	fcmpe	d1, d0
               	b.hi	<addr>
               	mov	x0, #0xb                // =11
               	ret
               	fcmpe	d1, d0
               	b.lt	<addr>
               	mov	x0, #0xc                // =12
               	ret
               	fcmpe	d0, d1
               	b.mi	<addr>
               	fcmpe	d0, d1
               	b.ge	<addr>
               	fcmp	d0, d1
               	b.eq	<addr>
               	fcmp	d0, d1
               	b.ne	<addr>
               	mov	x0, #0x10               // =16
               	ret
               	fmov	d0, #2.00000000
               	fcmpe	d1, d0
               	b.pl	<addr>
               	fcmpe	d1, d0
               	b.le	<addr>
               	mov	x0, #0x12               // =18
               	ret
               	fmov	d0, #1.00000000
               	fcmp	d1, d0
               	b.ne	<addr>
               	fcmpe	s2, s3
               	b.pl	<addr>
               	mov	x0, #0x14               // =20
               	ret
               	fcmpe	s2, s3
               	b.le	<addr>
               	mov	x0, #0x15               // =21
               	ret
               	fcmpe	s2, s3
               	b.hi	<addr>
               	mov	x0, #0x16               // =22
               	ret
               	fcmpe	s2, s3
               	b.lt	<addr>
               	mov	x0, #0x17               // =23
               	ret
               	fcmp	s2, s2
               	b.ne	<addr>
               	mov	x0, #0x18               // =24
               	ret
               	fcmp	s2, s2
               	b.eq	<addr>
               	fmov	s0, #2.00000000
               	fcmpe	s3, s0
               	b.pl	<addr>
               	mov	x0, #0x0                // =0
               	ret
               	mov	x0, #0x1a               // =26
               	ret
               	mov	x0, #0x19               // =25
               	ret
               	mov	x0, #0x13               // =19
               	ret
               	mov	x0, #0x11               // =17
               	ret
               	mov	x0, #0xf                // =15
               	ret
               	mov	x0, #0xe                // =14
               	ret
               	mov	x0, #0xd                // =13
               	ret
               	mov	x0, #0x8                // =8
               	ret
               	mov	x0, #0x7                // =7
               	ret
