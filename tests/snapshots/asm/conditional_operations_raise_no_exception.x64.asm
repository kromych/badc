
conditional_operations_raise_no_exception.x64:	file format elf64-x86-64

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

<root_f64>:
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edx, %eax
               	jge	<addr>
               	vmovq	(%rsi,%rax,8), %xmm0
               	movq	%rcx, %xmm15
               	comisd	%xmm15, %xmm0
               	jb	<addr>
               	sqrtsd	%xmm0, %xmm0
               	movsd	%xmm0, (%rdi,%rax,8)
               	jmp	<addr>
               	retq

<chosen_f64>:
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	%edx, %eax
               	jge	<addr>
               	vmovq	(%rsi,%rax,8), %xmm0
               	nopl	(%rax,%rax)
               	movq	%rcx, %xmm15
               	comisd	%xmm15, %xmm0
               	jb	<addr>
               	sqrtsd	%xmm0, %xmm0
               	jmp	<addr>
               	movabsq	$0x3ff0000000000000, %r11 # imm = 0x3FF0000000000000
               	movq	%r11, %xmm0
               	jmp	<addr>
               	retq

<share_f64>:
               	xorl	%ecx, %ecx
               	movsd	<rip>, %xmm1
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edx, %eax
               	jge	<addr>
               	vmovq	(%rsi,%rax,8), %xmm0
               	nopl	(%rax,%rax)
               	movq	%rcx, %xmm15
               	ucomisd	%xmm15, %xmm0
               	jp	<addr>
               	je	<addr>
               	vdivsd	%xmm0, %xmm1, %xmm2
               	movsd	%xmm2, (%rdi,%rax,8)
               	jmp	<addr>
               	retq

<local_f64>:
               	subq	$0x148, %rsp            # imm = 0x148
               	leaq	(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm14, 0x10(%rcx)
               	movups	%xmm14, 0x20(%rcx)
               	movups	%xmm14, 0x30(%rcx)
               	movups	%xmm14, 0x40(%rcx)
               	movups	%xmm14, 0x50(%rcx)
               	movups	%xmm14, 0x60(%rcx)
               	movups	%xmm14, 0x70(%rcx)
               	movups	%xmm14, 0x80(%rcx)
               	movups	%xmm14, 0x90(%rcx)
               	movups	%xmm14, 0xa0(%rcx)
               	movups	%xmm14, 0xb0(%rcx)
               	movups	%xmm14, 0xc0(%rcx)
               	movups	%xmm14, 0xd0(%rcx)
               	movups	%xmm14, 0xe0(%rcx)
               	movups	%xmm14, 0xf0(%rcx)
               	movups	%xmm14, 0x100(%rcx)
               	movups	%xmm14, 0x110(%rcx)
               	movups	%xmm14, 0x120(%rcx)
               	movups	%xmm14, 0x130(%rcx)
               	xorl	%edx, %edx
               	movsd	<rip>, %xmm1
               	movq	%rdx, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%esi, %eax
               	jge	<addr>
               	vmovq	(%rdi,%rax,8), %xmm0
               	movq	%rdx, %xmm15
               	ucomisd	%xmm15, %xmm0
               	jp	<addr>
               	je	<addr>
               	vdivsd	%xmm0, %xmm1, %xmm2
               	movsd	%xmm2, (%rsp,%rax,8)
               	jmp	<addr>
               	xorl	%eax, %eax
               	xorps	%xmm0, %xmm0
               	vaddsd	(%rsp,%rax,8), %xmm0, %xmm0
               	vaddsd	0x8(%rsp,%rax,8), %xmm0, %xmm0
               	vaddsd	0x10(%rsp,%rax,8), %xmm0, %xmm0
               	vaddsd	0x18(%rsp,%rax,8), %xmm0, %xmm0
               	addq	$0x4, %rax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	addq	$0x148, %rsp            # imm = 0x148
               	retq

<shares_f64>:
               	xorl	%eax, %eax
               	movsd	<rip>, %xmm0
               	cmpl	%edx, %eax
               	jge	<addr>
               	vdivsd	(%rsi,%rax,8), %xmm0, %xmm2
               	movsd	%xmm2, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	retq

<roots_f64>:
               	xorl	%eax, %eax
               	cmpl	%edx, %eax
               	jge	<addr>
               	vmovq	(%rsi,%rax,8), %xmm0
               	sqrtsd	%xmm0, %xmm0
               	movsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	retq

<root_f32>:
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edx, %eax
               	jge	<addr>
               	movss	(%rsi,%rax,4), %xmm0
               	xorps	%xmm1, %xmm1
               	comiss	%xmm1, %xmm0
               	jb	<addr>
               	sqrtss	%xmm0, %xmm0
               	movss	%xmm0, (%rdi,%rax,4)
               	jmp	<addr>
               	retq

<chosen_f32>:
               	xorl	%eax, %eax
               	jmp	<addr>
               	movss	%xmm0, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	%edx, %eax
               	jge	<addr>
               	movss	(%rsi,%rax,4), %xmm0
               	xorps	%xmm1, %xmm1
               	comiss	%xmm1, %xmm0
               	jb	<addr>
               	sqrtss	%xmm0, %xmm0
               	jmp	<addr>
               	movl	$0x3f800000, %r11d      # imm = 0x3F800000
               	movq	%r11, %xmm0
               	jmp	<addr>
               	retq

<share_f32>:
               	xorl	%eax, %eax
               	movss	<rip>, %xmm2
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edx, %eax
               	jge	<addr>
               	movss	(%rsi,%rax,4), %xmm0
               	xorps	%xmm1, %xmm1
               	nopl	(%rax,%rax)
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	vdivss	%xmm0, %xmm2, %xmm1
               	movss	%xmm1, (%rdi,%rax,4)
               	jmp	<addr>
               	retq

<local_f32>:
               	subq	$0xa8, %rsp
               	leaq	(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm14, 0x10(%rcx)
               	movups	%xmm14, 0x20(%rcx)
               	movups	%xmm14, 0x30(%rcx)
               	movups	%xmm14, 0x40(%rcx)
               	movups	%xmm14, 0x50(%rcx)
               	movups	%xmm14, 0x60(%rcx)
               	movups	%xmm14, 0x70(%rcx)
               	movups	%xmm14, 0x80(%rcx)
               	movups	%xmm14, 0x90(%rcx)
               	xorl	%eax, %eax
               	xorps	%xmm0, %xmm0
               	movss	<rip>, %xmm2
               	jmp	<addr>
               	incq	%rax
               	cmpl	%esi, %eax
               	jge	<addr>
               	movss	(%rdi,%rax,4), %xmm1
               	ucomiss	%xmm0, %xmm1
               	jp	<addr>
               	je	<addr>
               	vdivss	%xmm1, %xmm2, %xmm3
               	movss	%xmm3, (%rsp,%rax,4)
               	jmp	<addr>
               	xorl	%eax, %eax
               	xorps	%xmm0, %xmm0
               	vaddss	(%rsp,%rax,4), %xmm0, %xmm0
               	vaddss	0x4(%rsp,%rax,4), %xmm0, %xmm0
               	vaddss	0x8(%rsp,%rax,4), %xmm0, %xmm0
               	vaddss	0xc(%rsp,%rax,4), %xmm0, %xmm0
               	addq	$0x4, %rax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	addq	$0xa8, %rsp
               	retq

<shares_f32>:
               	xorl	%eax, %eax
               	movss	<rip>, %xmm0
               	cmpl	%edx, %eax
               	jge	<addr>
               	vdivss	(%rsi,%rax,4), %xmm0, %xmm2
               	movss	%xmm2, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	retq

<roots_f32>:
               	xorl	%eax, %eax
               	cmpl	%edx, %eax
               	jge	<addr>
               	movss	(%rsi,%rax,4), %xmm0
               	sqrtss	%xmm0, %xmm0
               	movss	%xmm0, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	retq

<main>:
               	pushq	%rax
               	pushq	%rbp
               	pushq	%rbx
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	imulq	$0x55555556, %rax, %rdx # imm = 0x55555556
               	shrq	$0x20, %rdx
               	leaq	(%rdx,%rdx,2), %r8
               	movq	%rax, %rdx
               	subq	%r8, %rdx
               	movl	$0x4, %r8d
               	movq	$-0x4, %r9
               	testq	%rdx, %rdx
               	cmoveq	%r9, %r8
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%r8, %xmm0
               	movsd	%xmm0, (%rsi,%rax,8)
               	movl	$0x2, %r8d
               	testq	%rdx, %rdx
               	cmoveq	%rcx, %r8
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%r8, %xmm0
               	movsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	movl	$0x1, %ebx
               	movl	$0x3d, %edi
               	callq	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movl	$0x1, %edi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	leaq	0x2(%rbx), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	movq	%rbx, %rcx
               	subq	%rax, %rcx
               	shlq	%rcx
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movl	$0x4, %edi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movl	$0x4, %edi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movl	$0x1, %edi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	incq	%rbx
               	cmpl	$0x28, %ebx
               	jle	<addr>
               	xorl	%ebp, %ebp
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	imulq	$0x55555556, %rax, %rdx # imm = 0x55555556
               	shrq	$0x20, %rdx
               	leaq	(%rdx,%rdx,2), %r8
               	movq	%rax, %rdx
               	subq	%r8, %rdx
               	movl	$0x4, %r8d
               	movq	$-0x4, %r9
               	testq	%rdx, %rdx
               	cmoveq	%r9, %r8
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%r8, %xmm0
               	movss	%xmm0, (%rsi,%rax,4)
               	movl	$0x2, %r8d
               	testq	%rdx, %rdx
               	cmoveq	%rcx, %r8
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%r8, %xmm0
               	movss	%xmm0, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	movl	$0x1, %ebx
               	movl	$0x3d, %edi
               	callq	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	nopl	(%rax,%rax)
               	callq	<addr>
               	movl	$0x1, %edi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi # <addr>
               	nopl	(%rax,%rax)
               	callq	<addr>
               	leaq	0x2(%rbx), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	movq	%rbx, %rcx
               	subq	%rax, %rcx
               	shlq	%rcx
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%rcx, %xmm1
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movl	$0x4, %edi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	nopl	(%rax,%rax)
               	callq	<addr>
               	movl	$0x4, %edi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movl	$0x1, %edi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	incq	%rbx
               	cmpl	$0x28, %ebx
               	jle	<addr>
               	xorl	%eax, %eax
               	testq	%rbp, %rbp
               	je	<addr>
               	movq	%rbp, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	leaq	0xa(%rax), %rbp
               	xorl	%ecx, %ecx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rbp
               	jmp	<addr>
               	movl	$0x5, %eax
               	jmp	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movl	$0x5, %ebp
               	jmp	<addr>
               	movl	$0x4, %ebp
               	jmp	<addr>
               	movl	$0x3, %ebp
               	jmp	<addr>
               	movl	$0x2, %ebp
               	jmp	<addr>
               	movl	$0x1, %ebp
               	jmp	<addr>
