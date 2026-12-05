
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
               	leaq	0x7(%rdx), %rax
               	movslq	%eax, %rax
               	movq	%rax, %rcx
               	shrq	$0x3d, %rcx
               	addq	%rcx, %rax
               	sarq	$0x3, %rax
               	movq	%rdx, %r8
               	shrq	$0x3d, %r8
               	leaq	(%rdx,%r8), %rcx
               	andq	$0x7, %rcx
               	subq	%r8, %rcx
               	cmpq	$0x8, %rcx
               	jae	<addr>
               	leaq	<rip>, %r11
               	movq	(%r11,%rcx,8), %r10
               	jmpq	*%r10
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
               	decq	%rax
               	nopl	(%rax)
               	testl	%eax, %eax
               	jg	<addr>
               	xorl	%eax, %eax
               	retq

<main>:
               	subq	$0x60, %rsp
               	pushq	%rbx
               	xorl	%edx, %edx
               	movl	$0x27, %eax
               	cmpq	$0x20, %rax
               	jl	<addr>
               	andq	$-0x10, %rax
               	leaq	0x10(%rsp), %rsi
               	leaq	0x38(%rsp), %rdi
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %r8d
               	vpinsrb	$0x1, %r8d, %xmm0, %xmm0
               	movl	$0x2, %r8d
               	vpinsrb	$0x2, %r8d, %xmm0, %xmm0
               	movl	$0x3, %r8d
               	vpinsrb	$0x3, %r8d, %xmm0, %xmm0
               	movl	$0x4, %r8d
               	vpinsrb	$0x4, %r8d, %xmm0, %xmm0
               	movl	$0x5, %r8d
               	vpinsrb	$0x5, %r8d, %xmm0, %xmm0
               	movl	$0x6, %r8d
               	vpinsrb	$0x6, %r8d, %xmm0, %xmm0
               	movl	$0x7, %r8d
               	vpinsrb	$0x7, %r8d, %xmm0, %xmm0
               	movl	$0x8, %r8d
               	vpinsrb	$0x8, %r8d, %xmm0, %xmm0
               	movl	$0x9, %r8d
               	vpinsrb	$0x9, %r8d, %xmm0, %xmm0
               	movl	$0xa, %r8d
               	vpinsrb	$0xa, %r8d, %xmm0, %xmm0
               	movl	$0xb, %r8d
               	vpinsrb	$0xb, %r8d, %xmm0, %xmm0
               	movl	$0xc, %r8d
               	vpinsrb	$0xc, %r8d, %xmm0, %xmm0
               	movl	$0xd, %r8d
               	vpinsrb	$0xd, %r8d, %xmm0, %xmm0
               	movl	$0xe, %r8d
               	vpinsrb	$0xe, %r8d, %xmm0, %xmm0
               	movl	$0xf, %r8d
               	vpinsrb	$0xf, %r8d, %xmm0, %xmm0
               	movl	$0x10, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastb	%xmm1, %xmm1
               	vpxor	%xmm2, %xmm2, %xmm2
               	leaq	(%rsi,%rcx), %r8
               	movups	%xmm0, (%r8)
               	leaq	(%rdi,%rcx), %r8
               	movups	%xmm2, (%r8)
               	vpaddb	%xmm1, %xmm0, %xmm0
               	addq	$0x10, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	cmpl	$0x27, %eax
               	jge	<addr>
               	movb	%al, 0x10(%rsp,%rax)
               	movb	%dl, 0x38(%rsp,%rax)
               	incq	%rax
               	nop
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
               	movq	%rdx, %rax
               	jmp	<addr>
