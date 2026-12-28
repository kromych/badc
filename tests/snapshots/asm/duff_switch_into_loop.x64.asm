
duff_switch_into_loop.x64:	file format elf64-x86-64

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

<send>:
               	movslq	%edx, %rdx
               	leal	0x7(%rdx), %eax
               	movslq	%eax, %rax
               	movq	%rax, %rcx
               	shrq	$0x3d, %rcx
               	addq	%rcx, %rax
               	sarq	$0x3, %rax
               	movq	%rdx, %r8
               	shrq	$0x3d, %r8
               	leal	(%rdx,%r8), %ecx
               	andq	$0x7, %rcx
               	subq	%r8, %rcx
               	cmpq	$0x8, %rcx
               	jae	<addr>
               	leaq	<rip>, %r11
               	jmpq	*(%r11,%rcx,8)
               	incq	%rdi
               	incq	%rsi
               	movsbq	-0x1(%rsi), %rcx
               	movb	%cl, -0x1(%rdi)
               	incq	%rdi
               	incq	%rsi
               	movsbq	-0x1(%rsi), %rcx
               	movb	%cl, -0x1(%rdi)
               	incq	%rdi
               	incq	%rsi
               	movsbq	-0x1(%rsi), %rcx
               	movb	%cl, -0x1(%rdi)
               	incq	%rdi
               	incq	%rsi
               	movsbq	-0x1(%rsi), %rcx
               	movb	%cl, -0x1(%rdi)
               	incq	%rdi
               	incq	%rsi
               	movsbq	-0x1(%rsi), %rcx
               	movb	%cl, -0x1(%rdi)
               	incq	%rdi
               	incq	%rsi
               	movsbq	-0x1(%rsi), %rcx
               	movb	%cl, -0x1(%rdi)
               	incq	%rdi
               	incq	%rsi
               	movsbq	-0x1(%rsi), %rcx
               	movb	%cl, -0x1(%rdi)
               	incq	%rdi
               	incq	%rsi
               	movsbq	-0x1(%rsi), %rcx
               	movb	%cl, -0x1(%rdi)
               	decl	%eax
               	testl	%eax, %eax
               	jg	<addr>
               	xorl	%eax, %eax
               	retq

<main>:
               	subq	$0x60, %rsp
               	pushq	%rbx
               	movl	$0x20, %eax
               	leaq	0x10(%rsp), %rdx
               	leaq	0x38(%rsp), %rsi
               	xorl	%ecx, %ecx
               	movabsq	$0x706050403020100, %r11 # imm = 0x706050403020100
               	vmovq	%r11, %xmm0
               	vpbroadcastq	%xmm0, %xmm0
               	movabsq	$0xf0e0d0c0b0a0908, %r11 # imm = 0xF0E0D0C0B0A0908
               	vmovq	%r11, %xmm1
               	vunpcklpd	%xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0]
               	movl	$0x10, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastb	%xmm1, %xmm1
               	vpxor	%xmm2, %xmm2, %xmm2
               	leaq	(%rdx,%rcx), %rdi
               	movups	%xmm0, (%rdi)
               	leaq	(%rsi,%rcx), %rdi
               	movups	%xmm2, (%rdi)
               	vpaddb	%xmm1, %xmm0, %xmm0
               	addq	$0x10, %rcx
               	cmpq	$0x20, %rcx
               	jne	<addr>
               	cmpl	$0x27, %eax
               	jge	<addr>
               	movb	%al, %cs:0x10(%rsp,%rax)
               	movb	$0x0, 0x38(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x27, %eax
               	jl	<addr>
               	leaq	0x38(%rsp), %rbx
               	movq	%rbx, %rdi
               	leaq	0x10(%rsp), %rsi
               	movl	$0x27, %edx
               	callq	<addr>
               	xorl	%eax, %eax
               	movsbq	0x38(%rsp,%rax), %rcx
               	movsbq	0x10(%rsp,%rax), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x27, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x60, %rsp
               	retq
               	movl	$0x1, %eax
               	popq	%rbx
               	addq	$0x60, %rsp
               	retq
