
strtof_and_wcstof_report_range_errors.x64:	file format elf64-x86-64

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

<main>:
               	subq	$0x58, %rsp
               	subq	$0x20, %rsp
               	movq	$0x0, 0x50(%rsp)
               	movq	$0x0, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	$0x0, 0x68(%rsp)
               	callq	<addr>
               	movl	$0x0, (%rax)
               	leaq	<rip>, %rdi
               	leaq	0x60(%rsp), %rsi
               	callq	<addr>
               	movss	<rip>, %xmm1 # <addr>
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movq	0x60(%rsp), %rax
               	cmpb	$0x0, (%rax)
               	jne	<addr>
               	callq	<addr>
               	cmpl	$0x22, (%rax)
               	jne	<addr>
               	xorl	%eax, %eax
               	incl	%eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	callq	<addr>
               	movl	$0x0, (%rax)
               	leaq	<rip>, %rdi
               	leaq	0x68(%rsp), %rsi
               	callq	<addr>
               	movss	<rip>, %xmm1 # <addr>
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movq	0x68(%rsp), %rax
               	cmpl	$0x0, (%rax)
               	jne	<addr>
               	callq	<addr>
               	cmpl	$0x22, (%rax)
               	jne	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	$0x0, 0x60(%rsp)
               	movq	$0x0, 0x68(%rsp)
               	callq	<addr>
               	movl	$0x0, (%rax)
               	leaq	<rip>, %rdi
               	leaq	0x60(%rsp), %rsi
               	callq	<addr>
               	movss	<rip>, %xmm1 # <addr>
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movq	0x60(%rsp), %rax
               	cmpb	$0x0, (%rax)
               	jne	<addr>
               	callq	<addr>
               	cmpl	$0x22, (%rax)
               	sete	%al
               	movzbq	%al, %rax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	callq	<addr>
               	movl	$0x0, (%rax)
               	leaq	<rip>, %rdi
               	leaq	0x68(%rsp), %rsi
               	callq	<addr>
               	movss	<rip>, %xmm1 # <addr>
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movq	0x68(%rsp), %rax
               	cmpl	$0x0, (%rax)
               	jne	<addr>
               	callq	<addr>
               	cmpl	$0x22, (%rax)
               	sete	%al
               	movzbq	%al, %rax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movq	$0x0, 0x60(%rsp)
               	movq	$0x0, 0x68(%rsp)
               	callq	<addr>
               	movl	$0x0, (%rax)
               	leaq	<rip>, %rdi
               	leaq	0x60(%rsp), %rsi
               	callq	<addr>
               	movss	<rip>, %xmm1 # <addr>
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movq	0x60(%rsp), %rax
               	cmpb	$0x0, (%rax)
               	jne	<addr>
               	callq	<addr>
               	cmpl	$0x22, (%rax)
               	sete	%al
               	movzbq	%al, %rax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	callq	<addr>
               	movl	$0x0, (%rax)
               	leaq	<rip>, %rdi
               	leaq	0x68(%rsp), %rsi
               	callq	<addr>
               	movss	<rip>, %xmm1 # <addr>
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movq	0x68(%rsp), %rax
               	cmpl	$0x0, (%rax)
               	jne	<addr>
               	callq	<addr>
               	cmpl	$0x22, (%rax)
               	sete	%al
               	movzbq	%al, %rax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	movq	$0x0, 0x60(%rsp)
               	movq	$0x0, 0x68(%rsp)
               	callq	<addr>
               	movl	$0x0, (%rax)
               	leaq	<rip>, %rdi
               	leaq	0x60(%rsp), %rsi
               	callq	<addr>
               	movss	<rip>, %xmm1 # <addr>
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movq	0x60(%rsp), %rax
               	cmpb	$0x0, (%rax)
               	jne	<addr>
               	callq	<addr>
               	cmpl	$0x22, (%rax)
               	sete	%al
               	movzbq	%al, %rax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	callq	<addr>
               	movl	$0x0, (%rax)
               	leaq	<rip>, %rdi
               	leaq	0x68(%rsp), %rsi
               	callq	<addr>
               	movss	<rip>, %xmm1 # <addr>
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movq	0x68(%rsp), %rax
               	cmpl	$0x0, (%rax)
               	jne	<addr>
               	callq	<addr>
               	cmpl	$0x22, (%rax)
               	sete	%al
               	movzbq	%al, %rax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	movq	$0x0, 0x60(%rsp)
               	movq	$0x0, 0x68(%rsp)
               	callq	<addr>
               	movl	$0x0, (%rax)
               	leaq	<rip>, %rdi
               	leaq	0x60(%rsp), %rsi
               	callq	<addr>
               	movss	<rip>, %xmm1 # <addr>
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movq	0x60(%rsp), %rax
               	cmpb	$0x0, (%rax)
               	jne	<addr>
               	callq	<addr>
               	cmpl	$0x22, (%rax)
               	jne	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	callq	<addr>
               	movl	$0x0, (%rax)
               	leaq	<rip>, %rdi
               	leaq	0x68(%rsp), %rsi
               	callq	<addr>
               	movss	<rip>, %xmm1 # <addr>
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movq	0x68(%rsp), %rax
               	cmpl	$0x0, (%rax)
               	jne	<addr>
               	callq	<addr>
               	cmpl	$0x22, (%rax)
               	jne	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	callq	<addr>
               	xorl	%esi, %esi
               	movl	%esi, (%rax)
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movsd	%xmm0, 0x48(%rsp)
               	callq	<addr>
               	movsd	0x48(%rsp), %xmm0
               	cmpl	$0x22, (%rax)
               	jne	<addr>
               	xorps	%xmm1, %xmm1
               	comiss	%xmm1, %xmm0
               	jbe	<addr>
               	movss	<rip>, %xmm1
               	comiss	%xmm0, %xmm1
               	ja	<addr>
               	movl	$0xa, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	leaq	<rip>, %rdi
               	leaq	0x50(%rsp), %rsi
               	callq	<addr>
               	fstpt	0x20(%rsp)
               	leaq	0x20(%rsp), %r9
               	leaq	0x30(%rsp), %rax
               	movabsq	$-0x4000000000000000, %rcx # imm = 0xC000000000000000
               	movq	%rcx, 0x30(%rsp)
               	movq	$0x3ffd, 0x38(%rsp)     # imm = 0x3FFD
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movq	0x50(%rsp), %rax
               	cmpb	$0x7a, (%rax)
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	leaq	<rip>, %rdi
               	leaq	0x58(%rsp), %rsi
               	callq	<addr>
               	fstpt	0x20(%rsp)
               	leaq	0x20(%rsp), %r9
               	movabsq	$-0x6000000000000000, %rax # imm = 0xA000000000000000
               	leaq	0x30(%rsp), %rcx
               	movq	%rax, 0x30(%rsp)
               	movq	$0xc000, 0x38(%rsp)     # imm = 0xC000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rcx, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movq	0x58(%rsp), %rax
               	cmpl	$0x0, (%rax)
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	movl	$0x4, %eax
               	jmp	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
