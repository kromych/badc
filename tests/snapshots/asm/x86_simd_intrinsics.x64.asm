
x86_simd_intrinsics.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<same>:
               	vpextrb	$0x0, %xmm0, %eax
               	movzbq	(%rdi), %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	xorl	%eax, %eax
               	retq
               	vpextrb	$0x1, %xmm0, %eax
               	movzbq	0x1(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0x2, %xmm0, %eax
               	movzbq	0x2(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0x3, %xmm0, %eax
               	movzbq	0x3(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0x4, %xmm0, %eax
               	movzbq	0x4(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0x5, %xmm0, %eax
               	movzbq	0x5(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0x6, %xmm0, %eax
               	movzbq	0x6(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0x7, %xmm0, %eax
               	movzbq	0x7(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0x8, %xmm0, %eax
               	movzbq	0x8(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0x9, %xmm0, %eax
               	movzbq	0x9(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0xa, %xmm0, %eax
               	movzbq	0xa(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0xb, %xmm0, %eax
               	movzbq	0xb(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0xc, %xmm0, %eax
               	movzbq	0xc(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0xd, %xmm0, %eax
               	movzbq	0xd(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0xe, %xmm0, %eax
               	movzbq	0xe(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0xf, %xmm0, %eax
               	movzbq	0xf(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movl	$0x1, %eax
               	retq

<aes128_known_answer>:
               	subq	$0xb8, %rsp
               	vmovdqu	<rip>, %xmm0 # <addr>
               	movups	%xmm0, (%rsp)
               	vmovdqu	<rip>, %xmm0 # <addr>
               	movups	%xmm0, 0x10(%rsp)
               	vmovdqu	<rip>, %xmm0 # <addr>
               	movups	%xmm0, 0x20(%rsp)
               	vmovdqu	<rip>, %xmm0 # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	vmovdqu	<rip>, %xmm0 # <addr>
               	movups	%xmm0, 0x40(%rsp)
               	vmovdqu	<rip>, %xmm0 # <addr>
               	movups	%xmm0, 0x50(%rsp)
               	vmovdqu	<rip>, %xmm0 # <addr>
               	movups	%xmm0, 0x60(%rsp)
               	vmovdqu	<rip>, %xmm0 # <addr>
               	movups	%xmm0, 0x70(%rsp)
               	vmovdqu	<rip>, %xmm0 # <addr>
               	movups	%xmm0, 0x80(%rsp)
               	vmovdqu	<rip>, %xmm0 # <addr>
               	movups	%xmm0, 0x90(%rsp)
               	leaq	(%rsp), %rcx
               	vmovdqu	<rip>, %xmm0 # <addr>
               	movups	%xmm0, 0xa0(%rsp)
               	movups	(%rsp), %xmm0
               	vpxor	<rip>, %xmm0, %xmm0 # <addr>
               	movl	$0x1, %eax
               	movq	%rax, %rdx
               	shlq	$0x4, %rdx
               	addq	%rcx, %rdx
               	movups	(%rdx), %xmm1
               	vaesenc	%xmm1, %xmm0, %xmm0
               	incq	%rax
               	cmpl	$0xa, %eax
               	jl	<addr>
               	movups	0xa0(%rsp), %xmm1
               	vaesenclast	%xmm1, %xmm0, %xmm0
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	xorl	%eax, %eax
               	addq	$0xb8, %rsp
               	retq
               	leaq	(%rsp), %rcx
               	movups	0xa0(%rsp), %xmm0
               	vpxor	<rip>, %xmm0, %xmm0 # <addr>
               	movl	$0x9, %eax
               	movq	%rax, %rdx
               	shlq	$0x4, %rdx
               	addq	%rcx, %rdx
               	movups	(%rdx), %xmm1
               	aesimc	%xmm1, %xmm1
               	vaesdec	%xmm1, %xmm0, %xmm0
               	decq	%rax
               	testl	%eax, %eax
               	jg	<addr>
               	movups	(%rsp), %xmm1
               	vaesdeclast	%xmm1, %xmm0, %xmm0
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	addq	$0xb8, %rsp
               	retq

<main>:
               	subq	$0x48, %rsp
               	vmovdqu	<rip>, %xmm0 # <addr>
               	movl	$0x8, %eax
               	movq	%rax, %xmm14
               	psrld	%xmm14, %xmm0
               	vpextrd	$0x3, %xmm0, %eax
               	cmpq	$0x112233, %rax         # imm = 0x112233
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x48, %rsp
               	retq
               	vmovdqu	<rip>, %xmm0 # <addr>
               	movl	$0xa0b0c0d, %eax        # imm = 0xA0B0C0D
               	pinsrd	$0x1, %eax, %xmm0
               	vpextrd	$0x1, %xmm0, %eax
               	cmpq	$0xa0b0c0d, %rax        # imm = 0xA0B0C0D
               	jne	<addr>
               	vmovd	%xmm0, %eax
               	cmpq	$0x11112222, %rax       # imm = 0x11112222
               	je	<addr>
               	movl	$0x1a, %eax
               	addq	$0x48, %rsp
               	retq
               	vmovdqu	<rip>, %xmm0 # <addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x21, %eax
               	addq	$0x48, %rsp
               	retq
               	vmovdqu	<rip>, %xmm0 # <addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x22, %eax
               	addq	$0x48, %rsp
               	retq
               	vmovdqu	<rip>, %xmm0 # <addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x23, %eax
               	addq	$0x48, %rsp
               	retq
               	vmovdqu	<rip>, %xmm0 # <addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x24, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x3, %eax
               	vpbroadcastd	<rip>, %xmm0 # <addr>
               	movq	%rax, %xmm14
               	psrad	%xmm14, %xmm0
               	vmovd	%xmm0, %eax
               	movl	$0xfffffff8, %r11d      # imm = 0xFFFFFFF8
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x40, %eax
               	addq	$0x48, %rsp
               	retq
               	vmovdqu	<rip>, %xmm1 # <addr>
               	movl	$0xbeef, %eax           # imm = 0xBEEF
               	movapd	%xmm1, %xmm0
               	pinsrw	$0x2, %eax, %xmm0
               	vpextrb	$0x4, %xmm0, %eax
               	cmpl	$0xef, %eax
               	jne	<addr>
               	vpextrb	$0x5, %xmm0, %eax
               	cmpl	$0xbe, %eax
               	jne	<addr>
               	vpextrb	$0x6, %xmm0, %eax
               	cmpl	$0x6, %eax
               	je	<addr>
               	movl	$0x42, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x1, %eax
               	xorl	%ecx, %ecx
               	movq	%rcx, %xmm0
               	vpinsrb	$0x0, %eax, %xmm0, %xmm0
               	movl	$0x2, %eax
               	vpinsrb	$0x1, %eax, %xmm0, %xmm0
               	movl	$0x3, %eax
               	vpinsrb	$0x2, %eax, %xmm0, %xmm0
               	movl	$0x4, %eax
               	vpinsrb	$0x3, %eax, %xmm0, %xmm0
               	movl	$0x5, %eax
               	vpinsrb	$0x4, %eax, %xmm0, %xmm0
               	movl	$0x6, %eax
               	vpinsrb	$0x5, %eax, %xmm0, %xmm0
               	movl	$0x7, %eax
               	vpinsrb	$0x6, %eax, %xmm0, %xmm0
               	movl	$0x8, %eax
               	vpinsrb	$0x7, %eax, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	xorl	%eax, %eax
               	vmovq	%rcx, %xmm0
               	vmovd	%xmm0, %ecx
               	cmpq	$0x4030201, %rcx        # imm = 0x4030201
               	jne	<addr>
               	vpextrd	$0x1, %xmm0, %ecx
               	cmpq	$0x8070605, %rcx        # imm = 0x8070605
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movups	%xmm1, (%rcx)
               	leaq	0x1(%rax), %rcx
               	movb	%cl, 0x28(%rsp,%rax)
               	movq	%rcx, %rax
               	cmpl	$0x18, %eax
               	jl	<addr>
               	movups	0x2b(%rsp), %xmm0
               	vpextrb	$0x0, %xmm0, %eax
               	cmpl	$0x4, %eax
               	jne	<addr>
               	vpextrb	$0xf, %xmm0, %eax
               	cmpl	$0x13, %eax
               	je	<addr>
               	movl	$0x51, %eax
               	addq	$0x48, %rsp
               	retq
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, 0x2d(%rsp)
               	cmpb	$0x5, 0x2c(%rsp)
               	jne	<addr>
               	cmpb	$0x16, 0x3d(%rsp)
               	je	<addr>
               	movl	$0x52, %eax
               	addq	$0x48, %rsp
               	retq
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x53, %eax
               	addq	$0x48, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x4c, %eax
               	addq	$0x48, %rsp
               	retq
