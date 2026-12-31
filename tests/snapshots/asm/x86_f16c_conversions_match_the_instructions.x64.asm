
x86_f16c_conversions_match_the_instructions.x64:	file format elf64-x86-64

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

<__badc_f32_to_f16>:
               	subq	$0x18, %rsp
               	movq	%rsi, %r11
               	movl	%edi, %edi
               	movq	%rdi, %rax
               	shrq	$0x10, %rax
               	andl	$0x8000, %eax           # imm = 0x8000
               	movq	%rdi, %r8
               	shrq	$0x17, %r8
               	andq	$0xff, %r8
               	andq	$0x7fffff, %rdi         # imm = 0x7FFFFF
               	cmpl	$0xff, %r8d
               	jne	<addr>
               	testl	%edi, %edi
               	jne	<addr>
               	orl	$0x7c00, %eax           # imm = 0x7C00
               	addq	$0x18, %rsp
               	retq
               	testl	$0x400000, %edi         # imm = 0x400000
               	jne	<addr>
               	orl	$0x1, (%rcx)
               	orl	$0x7e00, %eax           # imm = 0x7E00
               	movq	%rdi, %rcx
               	shrq	$0xd, %rcx
               	orl	%ecx, %eax
               	addq	$0x18, %rsp
               	retq
               	testl	%r8d, %r8d
               	jne	<addr>
               	testl	%edi, %edi
               	je	<addr>
               	testb	$0x40, %dl
               	je	<addr>
               	addq	$0x18, %rsp
               	retq
               	orl	$0x2, (%rcx)
               	movq	%rdi, %r9
               	orq	$0x800000, %r9          # imm = 0x800000
               	testq	%r8, %r8
               	cmoveq	%rdi, %r9
               	leaq	-0x96(%r8), %rsi
               	movq	$-0x95, %rdx
               	testq	%r8, %r8
               	cmoveq	%rdx, %rsi
               	leaq	0x1f(%rsi), %rdi
               	movl	$0x3f, %r8d
               	bsrl	%r9d, %edx
               	cmovel	%r8d, %edx
               	xorl	$0x1f, %edx
               	subq	%rdx, %rdi
               	leaq	-0xa(%rdi), %rdx
               	movq	$-0x18, %r8
               	cmpl	$-0xe, %edi
               	cmovlq	%r8, %rdx
               	subq	%rsi, %rdx
               	shrxq	%rdx, %r9, %rsi
               	xorl	%r8d, %r8d
               	cmpl	$0x20, %edx
               	movq	%r8, %r10
               	cmovlq	%rsi, %r10
               	movq	%r10, 0x8(%rsp)
               	cmpl	$0x20, %edx
               	jge	<addr>
               	movl	$0x1, %esi
               	shlxq	%rdx, %rsi, %rsi
               	leaq	-0x1(%rsi), %r8
               	andq	%r9, %r8
               	cmpl	$0x40, %edx
               	jge	<addr>
               	movl	$0x1, %esi
               	decq	%rdx
               	shlxq	%rdx, %rsi, %rsi
               	testl	%r8d, %r8d
               	jne	<addr>
               	xorl	%edx, %edx
               	movq	0x8(%rsp), %r10
               	addl	%edx, %r10d
               	cmpl	$-0xe, %edi
               	jl	<addr>
               	leal	0xf(%rdi), %edx
               	shll	$0xa, %edx
               	addl	%r10d, %edx
               	leal	-0x400(%rdx), %r10d
               	cmpl	$0x7c00, %r10d          # imm = 0x7C00
               	jb	<addr>
               	orl	$0x28, (%rcx)
               	movl	%r11d, %edx
               	andl	$0x3, %edx
               	movl	$0x1, %ecx
               	testl	%edx, %edx
               	je	<addr>
               	xorl	%esi, %esi
               	testl	%eax, %eax
               	setne	%dil
               	movzbq	%dil, %rdi
               	cmpl	$0x1, %edx
               	cmoveq	%rdi, %rsi
               	testq	%rsi, %rsi
               	jne	<addr>
               	xorl	%ecx, %ecx
               	testl	%eax, %eax
               	sete	%sil
               	movzbq	%sil, %rsi
               	cmpl	$0x2, %edx
               	cmoveq	%rsi, %rcx
               	movl	$0x7c00, %edx           # imm = 0x7C00
               	movl	$0x7bff, %esi           # imm = 0x7BFF
               	testq	%rcx, %rcx
               	movq	%rsi, %rcx
               	cmovneq	%rdx, %rcx
               	orl	%eax, %ecx
               	movq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq
               	movq	%rcx, %rsi
               	jmp	<addr>
               	testq	%r8, %r8
               	je	<addr>
               	movq	%r9, %r8
               	shrq	$0xd, %r8
               	cmpl	$-0xf, %edi
               	movl	$0x1, %edx
               	jl	<addr>
               	cmpl	$-0xf, %edi
               	sete	%sil
               	movzbq	%sil, %rsi
               	xorl	%edx, %edx
               	testq	%rsi, %rsi
               	je	<addr>
               	movl	%r9d, %esi
               	andl	$0x1fff, %esi           # imm = 0x1FFF
               	movl	$0x1000, %r9d           # imm = 0x1000
               	testl	%esi, %esi
               	jne	<addr>
               	xorl	%edx, %edx
               	addl	%r8d, %edx
               	cmpl	$0x800, %edx            # imm = 0x800
               	setb	%dl
               	movzbq	%dl, %rdx
               	movl	(%rcx), %esi
               	movl	$0x10, %edi
               	xorl	%r8d, %r8d
               	testq	%rdx, %rdx
               	movq	%r8, %rdx
               	cmovneq	%rdi, %rdx
               	orl	$0x20, %edx
               	orl	%edx, %esi
               	movl	%esi, (%rcx)
               	orl	%r10d, %eax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	addq	$0x18, %rsp
               	retq
               	movl	%r11d, %edi
               	andl	$0x3, %edi
               	testl	%edi, %edi
               	je	<addr>
               	cmpl	$0x2, %edi
               	jb	<addr>
               	cmpl	$0x2, %edi
               	jne	<addr>
               	testl	%eax, %eax
               	sete	%dl
               	movzbq	%dl, %rdx
               	jmp	<addr>
               	testl	%eax, %eax
               	setne	%dl
               	movzbq	%dl, %rdx
               	jmp	<addr>
               	cmpl	%r9d, %esi
               	movl	$0x1, %edi
               	ja	<addr>
               	movl	%r8d, %edi
               	andl	$0x1, %edi
               	testl	%edi, %edi
               	setne	%dil
               	movzbq	%dil, %rdi
               	cmpl	%r9d, %esi
               	cmovneq	%rdx, %rdi
               	movq	%rdi, %rdx
               	jmp	<addr>
               	movl	%r11d, %edx
               	andl	$0x3, %edx
               	testl	%edx, %edx
               	je	<addr>
               	cmpl	$0x2, %edx
               	jb	<addr>
               	cmpl	$0x2, %edx
               	je	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	testl	%eax, %eax
               	sete	%dl
               	movzbq	%dl, %rdx
               	jmp	<addr>
               	testl	%eax, %eax
               	setne	%dl
               	movzbq	%dl, %rdx
               	jmp	<addr>
               	cmpq	%rsi, %r8
               	movl	$0x1, %edx
               	ja	<addr>
               	xorl	%edx, %edx
               	movq	0x8(%rsp), %r10
               	andl	$0x1, %r10d
               	testl	%r10d, %r10d
               	setne	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%rsi, %r8
               	cmoveq	%r10, %rdx
               	jmp	<addr>
               	movq	$-0x1, %rsi
               	jmp	<addr>
               	movq	%r9, %r8
               	jmp	<addr>

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xa8, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbx
               	subq	$0x40, %rsp
               	andq	$-0x20, %rsp
               	leaq	-0x8(%rbp), %rax
               	stmxcsr	(%rax)
               	movl	-0x8(%rbp), %r15d
               	xorl	%ebx, %ebx
               	leaq	-0x60(%rbp), %rax
               	leaq	<rip>, %rcx # <addr>
               	imulq	$0x14, %rbx, %rdx
               	addq	%rdx, %rcx
               	movl	(%rcx), %r10d
               	movl	%r10d, (%rax)
               	vzeroupper
               	movl	0x8(%rcx), %eax
               	movl	%eax, -0x8(%rbp)
               	leaq	-0x8(%rbp), %rax
               	ldmxcsr	(%rax)
               	vmovss	-0x60(%rbp), %xmm0
               	movl	0x4(%rcx), %eax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	nop
               	cmpl	$0x3, %eax
               	jl	<addr>
               	cmpl	$0x3, %eax
               	je	<addr>
               	leaq	-0x8(%rbp), %rax
               	stmxcsr	(%rax)
               	movl	%cs:-0x8(%rbp), %r14d
               	movl	$0x0, -0x8(%rbp)
               	movq	%r14, %rsi
               	shrq	$0xd, %rsi
               	andl	$0x3, %esi
               	vmovss	%xmm0, -0x58(%rbp)
               	movl	-0x58(%rbp), %edi
               	movq	%r14, %rdx
               	leaq	-0x8(%rbp), %rcx
               	callq	<addr>
               	movq	%rax, %rcx
               	movl	-0x8(%rbp), %eax
               	testq	%rax, %rax
               	je	<addr>
               	orl	%r14d, %eax
               	movl	%eax, -0x38(%rbp)
               	leaq	-0x38(%rbp), %rax
               	ldmxcsr	(%rax)
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	leaq	-0x8(%rbp), %rax
               	stmxcsr	(%rax)
               	movl	-0x8(%rbp), %edx
               	andl	$0x3f, %edx
               	movl	%r15d, -0x8(%rbp)
               	leaq	-0x8(%rbp), %rax
               	ldmxcsr	(%rax)
               	leaq	<rip>, %rax # <addr>
               	imulq	$0x14, %rbx, %rsi
               	addq	%rsi, %rax
               	cmpl	0xc(%rax), %ecx
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	imulq	$0x14, %rbx, %rcx
               	addq	%rcx, %rax
               	cmpl	0x10(%rax), %edx
               	je	<addr>
               	jmp	<addr>
               	leaq	-0x8(%rbp), %rax
               	stmxcsr	(%rax)
               	movl	-0x8(%rbp), %r14d
               	movl	$0x0, -0x8(%rbp)
               	vmovss	%xmm0, -0x50(%rbp)
               	movl	-0x50(%rbp), %edi
               	movq	%r14, %rdx
               	movl	$0x3, %esi
               	leaq	-0x8(%rbp), %rcx
               	callq	<addr>
               	movq	%rax, %rcx
               	movl	-0x8(%rbp), %eax
               	testq	%rax, %rax
               	je	<addr>
               	orl	%r14d, %eax
               	movl	%eax, -0x38(%rbp)
               	leaq	-0x38(%rbp), %rax
               	ldmxcsr	(%rax)
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	jmp	<addr>
               	leaq	-0x8(%rbp), %rax
               	stmxcsr	(%rax)
               	movl	-0x8(%rbp), %r14d
               	movl	$0x0, -0x8(%rbp)
               	vmovss	%xmm0, -0x48(%rbp)
               	movl	-0x48(%rbp), %edi
               	movq	%r14, %rdx
               	movl	$0x2, %esi
               	leaq	-0x8(%rbp), %rcx
               	callq	<addr>
               	movq	%rax, %rcx
               	movl	-0x8(%rbp), %eax
               	testq	%rax, %rax
               	je	<addr>
               	orl	%r14d, %eax
               	movl	%eax, -0x38(%rbp)
               	leaq	-0x38(%rbp), %rax
               	ldmxcsr	(%rax)
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	jmp	<addr>
               	cmpl	$0x1, %eax
               	jl	<addr>
               	leaq	-0x8(%rbp), %rax
               	stmxcsr	(%rax)
               	movl	-0x8(%rbp), %r14d
               	movl	$0x0, -0x8(%rbp)
               	vmovss	%xmm0, -0x40(%rbp)
               	movl	-0x40(%rbp), %edi
               	movq	%r14, %rdx
               	movl	$0x1, %esi
               	leaq	-0x8(%rbp), %rcx
               	callq	<addr>
               	movq	%rax, %rcx
               	movl	-0x8(%rbp), %eax
               	testq	%rax, %rax
               	je	<addr>
               	orl	%r14d, %eax
               	movl	%eax, -0x38(%rbp)
               	leaq	-0x38(%rbp), %rax
               	ldmxcsr	(%rax)
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	jmp	<addr>
               	nop
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	-0x8(%rbp), %rax
               	stmxcsr	(%rax)
               	movl	-0x8(%rbp), %r14d
               	xorl	%esi, %esi
               	movl	%esi, -0x8(%rbp)
               	vmovss	%xmm0, -0x28(%rbp)
               	movl	-0x28(%rbp), %edi
               	movq	%r14, %rdx
               	leaq	-0x8(%rbp), %rcx
               	callq	<addr>
               	movq	%rax, %rcx
               	movl	-0x8(%rbp), %eax
               	testq	%rax, %rax
               	je	<addr>
               	orl	%r14d, %eax
               	movl	%eax, -0x38(%rbp)
               	leaq	-0x38(%rbp), %rax
               	ldmxcsr	(%rax)
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	jmp	<addr>
               	incq	%rbx
               	cmpl	$0x54, %ebx
               	jb	<addr>
               	movl	$0x33800000, -0x8(%rbp) # imm = 0x33800000
               	vmovss	-0x8(%rbp), %xmm0
               	vmovss	%xmm0, -0x68(%rbp)
               	cmpl	$0x33800000, -0x68(%rbp) # imm = 0x33800000
               	je	<addr>
               	movl	$0x2, %eax
               	leaq	-0xc0(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movl	$0x387fc000, -0x8(%rbp) # imm = 0x387FC000
               	vmovss	-0x8(%rbp), %xmm0
               	vmovss	%xmm0, -0x68(%rbp)
               	cmpl	$0x387fc000, -0x68(%rbp) # imm = 0x387FC000
               	jne	<addr>
               	movl	$0x38800000, -0x8(%rbp) # imm = 0x38800000
               	vmovss	-0x8(%rbp), %xmm0
               	vmovss	%xmm0, -0x68(%rbp)
               	cmpl	$0x38800000, -0x68(%rbp) # imm = 0x38800000
               	jne	<addr>
               	movl	$0x3f800000, -0x8(%rbp) # imm = 0x3F800000
               	vmovss	-0x8(%rbp), %xmm0
               	vmovss	%xmm0, -0x68(%rbp)
               	cmpl	$0x3f800000, -0x68(%rbp) # imm = 0x3F800000
               	jne	<addr>
               	movl	$0x477fe000, -0x8(%rbp) # imm = 0x477FE000
               	vmovss	-0x8(%rbp), %xmm0
               	vmovss	%xmm0, -0x68(%rbp)
               	cmpl	$0x477fe000, -0x68(%rbp) # imm = 0x477FE000
               	jne	<addr>
               	movl	$0xc77fe000, -0x8(%rbp) # imm = 0xC77FE000
               	vmovss	-0x8(%rbp), %xmm0
               	vmovss	%xmm0, -0x68(%rbp)
               	cmpl	$0xc77fe000, -0x68(%rbp) # imm = 0xC77FE000
               	jne	<addr>
               	movl	$0x7f800000, -0x8(%rbp) # imm = 0x7F800000
               	vmovss	-0x8(%rbp), %xmm0
               	vmovss	%xmm0, -0x68(%rbp)
               	cmpl	$0x7f800000, -0x68(%rbp) # imm = 0x7F800000
               	jne	<addr>
               	movl	$0x7fc02000, -0x8(%rbp) # imm = 0x7FC02000
               	vmovss	-0x8(%rbp), %xmm0
               	vmovss	%xmm0, -0x68(%rbp)
               	cmpl	$0x7fc02000, -0x68(%rbp) # imm = 0x7FC02000
               	jne	<addr>
               	movl	$0xffc02000, -0x8(%rbp) # imm = 0xFFC02000
               	vmovss	-0x8(%rbp), %xmm0
               	vmovss	%xmm0, -0x68(%rbp)
               	cmpl	$0xffc02000, -0x68(%rbp) # imm = 0xFFC02000
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	vmovups	(%rax), %ymm0
               	vmovups	%ymm0, -0x20(%rbp)
               	vmovaps	%ymm0, %ymm14
               	vmovups	%ymm14, -0x90(%rbp)
               	leaq	-0x38(%rbp), %rax
               	stmxcsr	(%rax)
               	movl	-0x38(%rbp), %ebx
               	xorl	%esi, %esi
               	movl	%esi, -0x40(%rbp)
               	vmovss	-0x20(%rbp), %xmm0
               	vmovss	%xmm0, -0x38(%rbp)
               	movl	-0x38(%rbp), %edi
               	movq	%rbx, %rdx
               	leaq	-0x40(%rbp), %rcx
               	vzeroupper
               	callq	<addr>
               	movw	%ax, -0x30(%rbp)
               	vmovss	-0x1c(%rbp), %xmm0
               	vmovss	%xmm0, -0x38(%rbp)
               	movl	-0x38(%rbp), %edi
               	movq	%rbx, %rdx
               	xorl	%esi, %esi
               	leaq	-0x40(%rbp), %rcx
               	callq	<addr>
               	movw	%ax, -0x2e(%rbp)
               	vmovss	-0x18(%rbp), %xmm0
               	vmovss	%xmm0, -0x38(%rbp)
               	movl	-0x38(%rbp), %edi
               	movq	%rbx, %rdx
               	xorl	%esi, %esi
               	leaq	-0x40(%rbp), %rcx
               	callq	<addr>
               	movw	%ax, -0x2c(%rbp)
               	vmovss	-0x14(%rbp), %xmm0
               	vmovss	%xmm0, -0x38(%rbp)
               	movl	-0x38(%rbp), %edi
               	movq	%rbx, %rdx
               	xorl	%esi, %esi
               	leaq	-0x40(%rbp), %rcx
               	callq	<addr>
               	movw	%ax, -0x2a(%rbp)
               	vmovss	-0x10(%rbp), %xmm0
               	vmovss	%xmm0, -0x38(%rbp)
               	movl	-0x38(%rbp), %edi
               	movq	%rbx, %rdx
               	xorl	%esi, %esi
               	leaq	-0x40(%rbp), %rcx
               	callq	<addr>
               	movw	%ax, -0x28(%rbp)
               	vmovss	-0xc(%rbp), %xmm0
               	vmovss	%xmm0, -0x38(%rbp)
               	movl	-0x38(%rbp), %edi
               	movq	%rbx, %rdx
               	xorl	%esi, %esi
               	leaq	-0x40(%rbp), %rcx
               	callq	<addr>
               	movw	%ax, -0x26(%rbp)
               	vmovss	-0x8(%rbp), %xmm0
               	vmovss	%xmm0, -0x38(%rbp)
               	movl	-0x38(%rbp), %edi
               	movq	%rbx, %rdx
               	xorl	%esi, %esi
               	leaq	-0x40(%rbp), %rcx
               	callq	<addr>
               	movw	%ax, -0x24(%rbp)
               	vmovss	-0x4(%rbp), %xmm0
               	vmovss	%xmm0, -0x38(%rbp)
               	movl	-0x38(%rbp), %edi
               	movq	%rbx, %rdx
               	xorl	%esi, %esi
               	leaq	-0x40(%rbp), %rcx
               	callq	<addr>
               	movw	%ax, -0x22(%rbp)
               	movl	-0x40(%rbp), %eax
               	testq	%rax, %rax
               	je	<addr>
               	orl	%ebx, %eax
               	movl	%eax, -0x8(%rbp)
               	leaq	-0x8(%rbp), %rax
               	ldmxcsr	(%rax)
               	vmovups	-0x30(%rbp), %xmm0
               	vmovdqu	-0x90(%rbp), %xmm1
               	vmovaps	%xmm1, %xmm2
               	vpermilps	$0x1, %xmm1, %xmm14 # xmm14 = xmm1[1,0,0,0]
               	vmovsd	%xmm14, -0x78(%rbp)
               	vpermilps	$0x2, %xmm1, %xmm14 # xmm14 = xmm1[2,0,0,0]
               	vmovsd	%xmm14, -0x80(%rbp)
               	vpermilps	$0x3, %xmm1, %xmm14 # xmm14 = xmm1[3,0,0,0]
               	vmovsd	%xmm14, -0x88(%rbp)
               	leaq	-0x10(%rbp), %rax
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rax)
               	vzeroupper
               	leaq	-0x28(%rbp), %rax
               	stmxcsr	(%rax)
               	movl	-0x28(%rbp), %ebx
               	xorl	%esi, %esi
               	movl	%esi, -0x38(%rbp)
               	vmovss	%xmm2, -0x28(%rbp)
               	movl	-0x28(%rbp), %edi
               	vmovups	%xmm0, -0xa0(%rbp)
               	movq	%rbx, %rdx
               	leaq	-0x38(%rbp), %rcx
               	callq	<addr>
               	vmovups	-0xa0(%rbp), %xmm0
               	movw	%ax, -0x10(%rbp)
               	vmovsd	-0x78(%rbp), %xmm14
               	vmovss	%xmm14, -0x28(%rbp)
               	movl	-0x28(%rbp), %edi
               	vmovups	%xmm0, -0xa0(%rbp)
               	movq	%rbx, %rdx
               	xorl	%esi, %esi
               	leaq	-0x38(%rbp), %rcx
               	callq	<addr>
               	vmovups	-0xa0(%rbp), %xmm0
               	movw	%ax, -0xe(%rbp)
               	vmovsd	-0x80(%rbp), %xmm14
               	vmovss	%xmm14, -0x28(%rbp)
               	movl	-0x28(%rbp), %edi
               	vmovups	%xmm0, -0xa0(%rbp)
               	movq	%rbx, %rdx
               	xorl	%esi, %esi
               	leaq	-0x38(%rbp), %rcx
               	callq	<addr>
               	vmovups	-0xa0(%rbp), %xmm0
               	movw	%ax, -0xc(%rbp)
               	vmovsd	-0x88(%rbp), %xmm14
               	vmovss	%xmm14, -0x28(%rbp)
               	movl	-0x28(%rbp), %edi
               	vmovups	%xmm0, -0xa0(%rbp)
               	movq	%rbx, %rdx
               	xorl	%esi, %esi
               	leaq	-0x38(%rbp), %rcx
               	callq	<addr>
               	vmovups	-0xa0(%rbp), %xmm0
               	movw	%ax, -0xa(%rbp)
               	movl	-0x38(%rbp), %eax
               	testq	%rax, %rax
               	je	<addr>
               	orl	%ebx, %eax
               	movl	%eax, -0x28(%rbp)
               	leaq	-0x28(%rbp), %rax
               	ldmxcsr	(%rax)
               	vmovups	-0x10(%rbp), %xmm1
               	vmovups	%xmm0, -0x10(%rbp)
               	vmovups	%xmm1, -0x20(%rbp)
               	xorl	%eax, %eax
               	leaq	<rip>, %r8 # <addr>
               	movzwq	-0x10(%rbp,%rax,2), %rdx
               	movzwq	(%r8,%rax,2), %rcx
               	cmpl	%ecx, %edx
               	jne	<addr>
               	movzwq	%cs:-0x20(%rbp,%rax,2), %rdx
               	xorl	%esi, %esi
               	cmpl	$0x4, %eax
               	cmovgeq	%rsi, %rcx
               	cmpl	%ecx, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	vpextrw	$0x0, %xmm0, %eax
               	movswq	%ax, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movl	%eax, %ecx
               	andl	$0x8000, %ecx           # imm = 0x8000
               	shll	$0x10, %ecx
               	movq	%rax, %rdx
               	shrq	$0xa, %rdx
               	andl	$0x1f, %edx
               	andq	$0x3ff, %rax            # imm = 0x3FF
               	cmpl	$0x1f, %edx
               	jne	<addr>
               	orl	$0x7f800000, %ecx       # imm = 0x7F800000
               	movq	%rax, %rdx
               	shlq	$0xd, %rdx
               	orq	$0x400000, %rdx         # imm = 0x400000
               	xorl	%esi, %esi
               	testq	%rax, %rax
               	cmoveq	%rsi, %rdx
               	orl	%edx, %ecx
               	movl	%ecx, -0x8(%rbp)
               	vmovss	-0x8(%rbp), %xmm1
               	vpextrw	$0x1, %xmm0, %eax
               	movswq	%ax, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movl	%eax, %ecx
               	andl	$0x8000, %ecx           # imm = 0x8000
               	shll	$0x10, %ecx
               	movq	%rax, %rdx
               	shrq	$0xa, %rdx
               	andl	$0x1f, %edx
               	andq	$0x3ff, %rax            # imm = 0x3FF
               	cmpl	$0x1f, %edx
               	jne	<addr>
               	orl	$0x7f800000, %ecx       # imm = 0x7F800000
               	movq	%rax, %rdx
               	shlq	$0xd, %rdx
               	orq	$0x400000, %rdx         # imm = 0x400000
               	xorl	%esi, %esi
               	testq	%rax, %rax
               	cmoveq	%rsi, %rdx
               	orl	%edx, %ecx
               	movl	%ecx, -0x8(%rbp)
               	vmovss	-0x8(%rbp), %xmm2
               	vinsertps	$0x10, %xmm2, %xmm1, %xmm1 # xmm1 = xmm1[0],xmm2[0],xmm1[2,3]
               	vpextrw	$0x2, %xmm0, %eax
               	movswq	%ax, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movl	%eax, %ecx
               	andl	$0x8000, %ecx           # imm = 0x8000
               	shll	$0x10, %ecx
               	movq	%rax, %rdx
               	shrq	$0xa, %rdx
               	andl	$0x1f, %edx
               	andq	$0x3ff, %rax            # imm = 0x3FF
               	cmpl	$0x1f, %edx
               	jne	<addr>
               	orl	$0x7f800000, %ecx       # imm = 0x7F800000
               	movq	%rax, %rdx
               	shlq	$0xd, %rdx
               	orq	$0x400000, %rdx         # imm = 0x400000
               	xorl	%esi, %esi
               	testq	%rax, %rax
               	cmoveq	%rsi, %rdx
               	orl	%edx, %ecx
               	movl	%ecx, -0x8(%rbp)
               	vmovss	-0x8(%rbp), %xmm2
               	vinsertps	$0x20, %xmm2, %xmm1, %xmm1 # xmm1 = xmm1[0,1],xmm2[0],xmm1[3]
               	vpextrw	$0x3, %xmm0, %eax
               	movswq	%ax, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movl	%eax, %ecx
               	andl	$0x8000, %ecx           # imm = 0x8000
               	shll	$0x10, %ecx
               	movq	%rax, %rdx
               	shrq	$0xa, %rdx
               	andl	$0x1f, %edx
               	andq	$0x3ff, %rax            # imm = 0x3FF
               	cmpl	$0x1f, %edx
               	jne	<addr>
               	orl	$0x7f800000, %ecx       # imm = 0x7F800000
               	movq	%rax, %rdx
               	shlq	$0xd, %rdx
               	orq	$0x400000, %rdx         # imm = 0x400000
               	xorl	%esi, %esi
               	testq	%rax, %rax
               	cmoveq	%rsi, %rdx
               	orl	%edx, %ecx
               	movl	%ecx, -0x8(%rbp)
               	vmovss	-0x8(%rbp), %xmm2
               	vinsertps	$0x30, %xmm2, %xmm1, %xmm1 # xmm1 = xmm1[0,1,2],xmm2[0]
               	vpextrw	$0x4, %xmm0, %eax
               	movswq	%ax, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movl	%eax, %ecx
               	andl	$0x8000, %ecx           # imm = 0x8000
               	shll	$0x10, %ecx
               	movq	%rax, %rdx
               	shrq	$0xa, %rdx
               	andl	$0x1f, %edx
               	andq	$0x3ff, %rax            # imm = 0x3FF
               	cmpl	$0x1f, %edx
               	jne	<addr>
               	orl	$0x7f800000, %ecx       # imm = 0x7F800000
               	movq	%rax, %rdx
               	shlq	$0xd, %rdx
               	orq	$0x400000, %rdx         # imm = 0x400000
               	xorl	%esi, %esi
               	testq	%rax, %rax
               	cmoveq	%rsi, %rdx
               	orl	%edx, %ecx
               	movl	%ecx, -0x8(%rbp)
               	vmovss	-0x8(%rbp), %xmm2
               	vpextrw	$0x5, %xmm0, %eax
               	movswq	%ax, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movl	%eax, %ecx
               	andl	$0x8000, %ecx           # imm = 0x8000
               	shll	$0x10, %ecx
               	movq	%rax, %rdx
               	shrq	$0xa, %rdx
               	andl	$0x1f, %edx
               	andq	$0x3ff, %rax            # imm = 0x3FF
               	cmpl	$0x1f, %edx
               	jne	<addr>
               	orl	$0x7f800000, %ecx       # imm = 0x7F800000
               	movq	%rax, %rdx
               	shlq	$0xd, %rdx
               	orq	$0x400000, %rdx         # imm = 0x400000
               	xorl	%esi, %esi
               	testq	%rax, %rax
               	cmoveq	%rsi, %rdx
               	orl	%edx, %ecx
               	movl	%ecx, -0x8(%rbp)
               	vmovss	-0x8(%rbp), %xmm3
               	vinsertps	$0x10, %xmm3, %xmm2, %xmm2 # xmm2 = xmm2[0],xmm3[0],xmm2[2,3]
               	vpextrw	$0x6, %xmm0, %eax
               	movswq	%ax, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movl	%eax, %ecx
               	andl	$0x8000, %ecx           # imm = 0x8000
               	shll	$0x10, %ecx
               	movq	%rax, %rdx
               	shrq	$0xa, %rdx
               	andl	$0x1f, %edx
               	andq	$0x3ff, %rax            # imm = 0x3FF
               	cmpl	$0x1f, %edx
               	jne	<addr>
               	orl	$0x7f800000, %ecx       # imm = 0x7F800000
               	movq	%rax, %rdx
               	shlq	$0xd, %rdx
               	orq	$0x400000, %rdx         # imm = 0x400000
               	xorl	%esi, %esi
               	testq	%rax, %rax
               	cmoveq	%rsi, %rdx
               	orl	%edx, %ecx
               	movl	%ecx, -0x8(%rbp)
               	vmovss	-0x8(%rbp), %xmm3
               	vinsertps	$0x20, %xmm3, %xmm2, %xmm2 # xmm2 = xmm2[0,1],xmm3[0],xmm2[3]
               	vpextrw	$0x7, %xmm0, %eax
               	movswq	%ax, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movl	%eax, %ecx
               	andl	$0x8000, %ecx           # imm = 0x8000
               	shll	$0x10, %ecx
               	movq	%rax, %rdx
               	shrq	$0xa, %rdx
               	andl	$0x1f, %edx
               	andq	$0x3ff, %rax            # imm = 0x3FF
               	cmpl	$0x1f, %edx
               	jne	<addr>
               	orl	$0x7f800000, %ecx       # imm = 0x7F800000
               	movq	%rax, %rdx
               	shlq	$0xd, %rdx
               	orq	$0x400000, %rdx         # imm = 0x400000
               	xorl	%esi, %esi
               	testq	%rax, %rax
               	cmoveq	%rsi, %rdx
               	orl	%edx, %ecx
               	movl	%ecx, -0x8(%rbp)
               	vmovss	-0x8(%rbp), %xmm3
               	vinsertps	$0x30, %xmm3, %xmm2, %xmm2 # xmm2 = xmm2[0,1,2],xmm3[0]
               	vinserti128	$0x1, %xmm2, %ymm1, %ymm1
               	vmovups	%ymm1, (%rsp)
               	vzeroupper
               	vpextrw	$0x0, %xmm0, %eax
               	movswq	%ax, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movl	%eax, %ecx
               	andl	$0x8000, %ecx           # imm = 0x8000
               	shll	$0x10, %ecx
               	movq	%rax, %rdx
               	shrq	$0xa, %rdx
               	andl	$0x1f, %edx
               	andq	$0x3ff, %rax            # imm = 0x3FF
               	cmpl	$0x1f, %edx
               	jne	<addr>
               	orl	$0x7f800000, %ecx       # imm = 0x7F800000
               	movq	%rax, %rdx
               	shlq	$0xd, %rdx
               	orq	$0x400000, %rdx         # imm = 0x400000
               	xorl	%esi, %esi
               	testq	%rax, %rax
               	cmoveq	%rsi, %rdx
               	orl	%edx, %ecx
               	movl	%ecx, -0x8(%rbp)
               	vmovss	-0x8(%rbp), %xmm1
               	vpextrw	$0x1, %xmm0, %eax
               	movswq	%ax, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movl	%eax, %ecx
               	andl	$0x8000, %ecx           # imm = 0x8000
               	shll	$0x10, %ecx
               	movq	%rax, %rdx
               	shrq	$0xa, %rdx
               	andl	$0x1f, %edx
               	andq	$0x3ff, %rax            # imm = 0x3FF
               	cmpl	$0x1f, %edx
               	jne	<addr>
               	orl	$0x7f800000, %ecx       # imm = 0x7F800000
               	movq	%rax, %rdx
               	shlq	$0xd, %rdx
               	orq	$0x400000, %rdx         # imm = 0x400000
               	xorl	%esi, %esi
               	testq	%rax, %rax
               	cmoveq	%rsi, %rdx
               	orl	%edx, %ecx
               	movl	%ecx, -0x8(%rbp)
               	vmovss	-0x8(%rbp), %xmm2
               	vinsertps	$0x10, %xmm2, %xmm1, %xmm1 # xmm1 = xmm1[0],xmm2[0],xmm1[2,3]
               	vpextrw	$0x2, %xmm0, %eax
               	movswq	%ax, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movl	%eax, %ecx
               	andl	$0x8000, %ecx           # imm = 0x8000
               	shll	$0x10, %ecx
               	movq	%rax, %rdx
               	shrq	$0xa, %rdx
               	andl	$0x1f, %edx
               	andq	$0x3ff, %rax            # imm = 0x3FF
               	cmpl	$0x1f, %edx
               	jne	<addr>
               	orl	$0x7f800000, %ecx       # imm = 0x7F800000
               	movq	%rax, %rdx
               	shlq	$0xd, %rdx
               	orq	$0x400000, %rdx         # imm = 0x400000
               	xorl	%esi, %esi
               	testq	%rax, %rax
               	cmoveq	%rsi, %rdx
               	orl	%edx, %ecx
               	movl	%ecx, -0x8(%rbp)
               	vmovss	-0x8(%rbp), %xmm2
               	vinsertps	$0x20, %xmm2, %xmm1, %xmm1 # xmm1 = xmm1[0,1],xmm2[0],xmm1[3]
               	vpextrw	$0x3, %xmm0, %eax
               	movswq	%ax, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movl	%eax, %ecx
               	andl	$0x8000, %ecx           # imm = 0x8000
               	shll	$0x10, %ecx
               	movq	%rax, %rdx
               	shrq	$0xa, %rdx
               	andl	$0x1f, %edx
               	andq	$0x3ff, %rax            # imm = 0x3FF
               	cmpl	$0x1f, %edx
               	jne	<addr>
               	orl	$0x7f800000, %ecx       # imm = 0x7F800000
               	movq	%rax, %rdx
               	shlq	$0xd, %rdx
               	orq	$0x400000, %rdx         # imm = 0x400000
               	xorl	%esi, %esi
               	testq	%rax, %rax
               	cmoveq	%rsi, %rdx
               	orl	%edx, %ecx
               	movl	%ecx, -0x8(%rbp)
               	vmovss	-0x8(%rbp), %xmm0
               	vinsertps	$0x30, %xmm0, %xmm1, %xmm0 # xmm0 = xmm1[0,1,2],xmm0[0]
               	vmovups	%xmm0, 0x20(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	%rcx, %rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	leaq	(%rsp), %rcx
               	vmovss	(%rsp,%rax,4), %xmm1
               	leaq	0x1(%rax), %rcx
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2ss	%rcx, %xmm0, %xmm0
               	vucomiss	%xmm0, %xmm1
               	jp	<addr>
               	jne	<addr>
               	nopl	(%rax)
               	cmpl	$0x4, %eax
               	jge	<addr>
               	leaq	0x20(%rsp), %rdx
               	vmovss	0x20(%rsp,%rax,4), %xmm1
               	vucomiss	%xmm0, %xmm1
               	jp	<addr>
               	je	<addr>
               	movl	$0x4, %eax
               	leaq	-0xc0(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	xorl	%eax, %eax
               	leaq	-0xc0(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	testl	%edx, %edx
               	jne	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1f, %edx
               	bsrl	%eax, %esi
               	xorl	$0x1f, %esi
               	subq	%rsi, %rdx
               	leal	0x67(%rdx), %esi
               	shll	$0x17, %esi
               	orl	%ecx, %esi
               	movl	$0x17, %ecx
               	subq	%rdx, %rcx
               	shlxq	%rcx, %rax, %rcx
               	andl	$0x7fffff, %ecx         # imm = 0x7FFFFF
               	orl	%esi, %ecx
               	jmp	<addr>
               	addl	$0x70, %edx
               	shll	$0x17, %edx
               	orl	%ecx, %edx
               	movl	%eax, %ecx
               	shll	$0xd, %ecx
               	orl	%edx, %ecx
               	jmp	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1f, %edx
               	bsrl	%eax, %esi
               	xorl	$0x1f, %esi
               	subq	%rsi, %rdx
               	leal	0x67(%rdx), %esi
               	shll	$0x17, %esi
               	orl	%ecx, %esi
               	movl	$0x17, %ecx
               	subq	%rdx, %rcx
               	shlxq	%rcx, %rax, %rcx
               	andl	$0x7fffff, %ecx         # imm = 0x7FFFFF
               	orl	%esi, %ecx
               	jmp	<addr>
               	addl	$0x70, %edx
               	shll	$0x17, %edx
               	orl	%ecx, %edx
               	movl	%eax, %ecx
               	shll	$0xd, %ecx
               	orl	%edx, %ecx
               	jmp	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1f, %edx
               	bsrl	%eax, %esi
               	xorl	$0x1f, %esi
               	subq	%rsi, %rdx
               	leal	0x67(%rdx), %esi
               	shll	$0x17, %esi
               	orl	%ecx, %esi
               	movl	$0x17, %ecx
               	subq	%rdx, %rcx
               	shlxq	%rcx, %rax, %rcx
               	andl	$0x7fffff, %ecx         # imm = 0x7FFFFF
               	orl	%esi, %ecx
               	jmp	<addr>
               	addl	$0x70, %edx
               	shll	$0x17, %edx
               	orl	%ecx, %edx
               	movl	%eax, %ecx
               	shll	$0xd, %ecx
               	orl	%edx, %ecx
               	jmp	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1f, %edx
               	bsrl	%eax, %esi
               	xorl	$0x1f, %esi
               	subq	%rsi, %rdx
               	leal	0x67(%rdx), %esi
               	shll	$0x17, %esi
               	orl	%ecx, %esi
               	movl	$0x17, %ecx
               	subq	%rdx, %rcx
               	shlxq	%rcx, %rax, %rcx
               	andl	$0x7fffff, %ecx         # imm = 0x7FFFFF
               	orl	%esi, %ecx
               	jmp	<addr>
               	addl	$0x70, %edx
               	shll	$0x17, %edx
               	orl	%ecx, %edx
               	movl	%eax, %ecx
               	shll	$0xd, %ecx
               	orl	%edx, %ecx
               	jmp	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1f, %edx
               	bsrl	%eax, %esi
               	xorl	$0x1f, %esi
               	subq	%rsi, %rdx
               	leal	0x67(%rdx), %esi
               	shll	$0x17, %esi
               	orl	%ecx, %esi
               	movl	$0x17, %ecx
               	subq	%rdx, %rcx
               	shlxq	%rcx, %rax, %rcx
               	andl	$0x7fffff, %ecx         # imm = 0x7FFFFF
               	orl	%esi, %ecx
               	jmp	<addr>
               	addl	$0x70, %edx
               	shll	$0x17, %edx
               	orl	%ecx, %edx
               	movl	%eax, %ecx
               	shll	$0xd, %ecx
               	orl	%edx, %ecx
               	jmp	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1f, %edx
               	bsrl	%eax, %esi
               	xorl	$0x1f, %esi
               	subq	%rsi, %rdx
               	leal	0x67(%rdx), %esi
               	shll	$0x17, %esi
               	orl	%ecx, %esi
               	movl	$0x17, %ecx
               	subq	%rdx, %rcx
               	shlxq	%rcx, %rax, %rcx
               	andl	$0x7fffff, %ecx         # imm = 0x7FFFFF
               	orl	%esi, %ecx
               	jmp	<addr>
               	addl	$0x70, %edx
               	shll	$0x17, %edx
               	orl	%ecx, %edx
               	movl	%eax, %ecx
               	shll	$0xd, %ecx
               	orl	%edx, %ecx
               	jmp	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1f, %edx
               	bsrl	%eax, %esi
               	xorl	$0x1f, %esi
               	subq	%rsi, %rdx
               	leal	0x67(%rdx), %esi
               	shll	$0x17, %esi
               	orl	%ecx, %esi
               	movl	$0x17, %ecx
               	subq	%rdx, %rcx
               	shlxq	%rcx, %rax, %rcx
               	andl	$0x7fffff, %ecx         # imm = 0x7FFFFF
               	orl	%esi, %ecx
               	jmp	<addr>
               	addl	$0x70, %edx
               	shll	$0x17, %edx
               	orl	%ecx, %edx
               	movl	%eax, %ecx
               	shll	$0xd, %ecx
               	orl	%edx, %ecx
               	jmp	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1f, %edx
               	bsrl	%eax, %esi
               	xorl	$0x1f, %esi
               	subq	%rsi, %rdx
               	leal	0x67(%rdx), %esi
               	shll	$0x17, %esi
               	orl	%ecx, %esi
               	movl	$0x17, %ecx
               	subq	%rdx, %rcx
               	shlxq	%rcx, %rax, %rcx
               	andl	$0x7fffff, %ecx         # imm = 0x7FFFFF
               	orl	%esi, %ecx
               	jmp	<addr>
               	addl	$0x70, %edx
               	shll	$0x17, %edx
               	orl	%ecx, %edx
               	movl	%eax, %ecx
               	shll	$0xd, %ecx
               	orl	%edx, %ecx
               	jmp	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1f, %edx
               	bsrl	%eax, %esi
               	xorl	$0x1f, %esi
               	subq	%rsi, %rdx
               	leal	0x67(%rdx), %esi
               	shll	$0x17, %esi
               	orl	%ecx, %esi
               	movl	$0x17, %ecx
               	subq	%rdx, %rcx
               	shlxq	%rcx, %rax, %rcx
               	andl	$0x7fffff, %ecx         # imm = 0x7FFFFF
               	orl	%esi, %ecx
               	jmp	<addr>
               	addl	$0x70, %edx
               	shll	$0x17, %edx
               	orl	%ecx, %edx
               	movl	%eax, %ecx
               	shll	$0xd, %ecx
               	orl	%edx, %ecx
               	jmp	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1f, %edx
               	bsrl	%eax, %esi
               	xorl	$0x1f, %esi
               	subq	%rsi, %rdx
               	leal	0x67(%rdx), %esi
               	shll	$0x17, %esi
               	orl	%ecx, %esi
               	movl	$0x17, %ecx
               	subq	%rdx, %rcx
               	shlxq	%rcx, %rax, %rcx
               	andl	$0x7fffff, %ecx         # imm = 0x7FFFFF
               	orl	%esi, %ecx
               	jmp	<addr>
               	addl	$0x70, %edx
               	shll	$0x17, %edx
               	orl	%ecx, %edx
               	movl	%eax, %ecx
               	shll	$0xd, %ecx
               	orl	%edx, %ecx
               	jmp	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1f, %edx
               	bsrl	%eax, %esi
               	xorl	$0x1f, %esi
               	subq	%rsi, %rdx
               	leal	0x67(%rdx), %esi
               	shll	$0x17, %esi
               	orl	%ecx, %esi
               	movl	$0x17, %ecx
               	subq	%rdx, %rcx
               	shlxq	%rcx, %rax, %rcx
               	andl	$0x7fffff, %ecx         # imm = 0x7FFFFF
               	orl	%esi, %ecx
               	jmp	<addr>
               	addl	$0x70, %edx
               	shll	$0x17, %edx
               	orl	%ecx, %edx
               	movl	%eax, %ecx
               	shll	$0xd, %ecx
               	orl	%edx, %ecx
               	jmp	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1f, %edx
               	bsrl	%eax, %esi
               	xorl	$0x1f, %esi
               	subq	%rsi, %rdx
               	leal	0x67(%rdx), %esi
               	shll	$0x17, %esi
               	orl	%ecx, %esi
               	movl	$0x17, %ecx
               	subq	%rdx, %rcx
               	shlxq	%rcx, %rax, %rcx
               	andl	$0x7fffff, %ecx         # imm = 0x7FFFFF
               	orl	%esi, %ecx
               	jmp	<addr>
               	addl	$0x70, %edx
               	shll	$0x17, %edx
               	orl	%ecx, %edx
               	movl	%eax, %ecx
               	shll	$0xd, %ecx
               	orl	%edx, %ecx
               	jmp	<addr>
               	movl	$0x3, %eax
               	leaq	-0xc0(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movl	$0x1, %eax
               	leaq	-0xc0(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq
