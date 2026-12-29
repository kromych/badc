
records_of_doubles_across_loops.x64:	file format elf64-x86-64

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

<orbit>:
               	movq	%rdi, %rax
               	movsd	(%rdx), %xmm1
               	movsd	0x8(%rdx), %xmm2
               	movsd	0x10(%rdx), %xmm3
               	movsd	0x18(%rdx), %xmm4
               	xorl	%ecx, %ecx
               	movsd	<rip>, %xmm6 # <addr>
               	cmpl	%esi, %ecx
               	jge	<addr>
               	vmulsd	%xmm2, %xmm2, %xmm5
               	movapd	%xmm5, %xmm7
               	vfmadd231sd	%xmm1, %xmm1, %xmm7 # xmm7 = (xmm1 * xmm1) + xmm7
               	vdivsd	%xmm7, %xmm6, %xmm5
               	vxorpd	<rip>, %xmm1, %xmm7 # <addr>
               	mulsd	%xmm5, %xmm7
               	vxorpd	<rip>, %xmm2, %xmm8 # <addr>
               	vmulsd	%xmm5, %xmm8, %xmm5
               	vfmadd231sd	%xmm3, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm3) + xmm1
               	vfmadd231sd	%xmm4, %xmm0, %xmm2 # xmm2 = (xmm0 * xmm4) + xmm2
               	vfmadd231sd	%xmm7, %xmm0, %xmm3 # xmm3 = (xmm0 * xmm7) + xmm3
               	vfmadd231sd	%xmm5, %xmm0, %xmm4 # xmm4 = (xmm0 * xmm5) + xmm4
               	incl	%ecx
               	cmpl	%esi, %ecx
               	jl	<addr>
               	movsd	%xmm1, (%rax)
               	movsd	%xmm2, 0x8(%rax)
               	movsd	%xmm3, 0x10(%rax)
               	movsd	%xmm4, 0x18(%rax)
               	retq

<digest>:
               	movsd	(%rsi), %xmm1
               	movq	%xmm1, %rax
               	movsd	0x8(%rsi), %xmm2
               	movsd	0x10(%rsi), %xmm3
               	movsd	0x18(%rsi), %xmm4
               	shrq	$0x28, %rax
               	movsd	<rip>, %xmm5 # <addr>
               	vmulsd	%xmm2, %xmm2, %xmm6
               	movapd	%xmm6, %xmm7
               	vfmadd231sd	%xmm1, %xmm1, %xmm7 # xmm7 = (xmm1 * xmm1) + xmm7
               	vdivsd	%xmm7, %xmm5, %xmm6
               	vxorpd	<rip>, %xmm1, %xmm7 # <addr>
               	mulsd	%xmm6, %xmm7
               	vxorpd	<rip>, %xmm2, %xmm8 # <addr>
               	vmulsd	%xmm6, %xmm8, %xmm6
               	vfmadd231sd	%xmm3, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm3) + xmm1
               	vfmadd231sd	%xmm4, %xmm0, %xmm2 # xmm2 = (xmm0 * xmm4) + xmm2
               	vfmadd231sd	%xmm7, %xmm0, %xmm3 # xmm3 = (xmm0 * xmm7) + xmm3
               	vfmadd231sd	%xmm6, %xmm0, %xmm4 # xmm4 = (xmm0 * xmm6) + xmm4
               	movq	%xmm1, %rcx
               	imulq	$0x1f, %rax, %rax
               	shrq	$0x28, %rcx
               	addq	%rax, %rcx
               	vmulsd	%xmm2, %xmm2, %xmm6
               	movapd	%xmm6, %xmm7
               	vfmadd231sd	%xmm1, %xmm1, %xmm7 # xmm7 = (xmm1 * xmm1) + xmm7
               	vdivsd	%xmm7, %xmm5, %xmm6
               	vxorpd	<rip>, %xmm1, %xmm7 # <addr>
               	mulsd	%xmm6, %xmm7
               	vxorpd	<rip>, %xmm2, %xmm8 # <addr>
               	vmulsd	%xmm6, %xmm8, %xmm6
               	vfmadd231sd	%xmm3, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm3) + xmm1
               	vfmadd231sd	%xmm4, %xmm0, %xmm2 # xmm2 = (xmm0 * xmm4) + xmm2
               	vfmadd231sd	%xmm7, %xmm0, %xmm3 # xmm3 = (xmm0 * xmm7) + xmm3
               	vfmadd231sd	%xmm6, %xmm0, %xmm4 # xmm4 = (xmm0 * xmm6) + xmm4
               	movq	%xmm1, %rax
               	imulq	$0x1f, %rcx, %rcx
               	shrq	$0x28, %rax
               	addq	%rcx, %rax
               	vmulsd	%xmm2, %xmm2, %xmm6
               	vfmadd231sd	%xmm1, %xmm1, %xmm6 # xmm6 = (xmm1 * xmm1) + xmm6
               	divsd	%xmm6, %xmm5
               	vxorpd	<rip>, %xmm1, %xmm6 # <addr>
               	mulsd	%xmm5, %xmm6
               	vxorpd	<rip>, %xmm2, %xmm7 # <addr>
               	vmulsd	%xmm5, %xmm7, %xmm5
               	vfmadd231sd	%xmm3, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm3) + xmm1
               	vfmadd231sd	%xmm4, %xmm0, %xmm2 # xmm2 = (xmm0 * xmm4) + xmm2
               	vfmadd231sd	%xmm6, %xmm0, %xmm3 # xmm3 = (xmm0 * xmm6) + xmm3
               	vfmadd231sd	%xmm5, %xmm0, %xmm4 # xmm4 = (xmm0 * xmm5) + xmm4
               	movq	%xmm1, %rcx
               	movq	%xmm2, %rdx
               	movq	%xmm3, %rsi
               	movq	%xmm4, %rdi
               	xorq	%rcx, %rax
               	xorq	%rdx, %rax
               	xorq	%rsi, %rax
               	xorq	%rdi, %rax
               	retq

<joined>:
               	xorps	%xmm1, %xmm1
               	vmulsd	%xmm1, %xmm0, %xmm1
               	vaddsd	<rip>, %xmm1, %xmm1 # <addr>
               	movabsq	$0x3ff0000000000000, %r11 # imm = 0x3FF0000000000000
               	movq	%r11, %xmm2
               	addsd	%xmm2, %xmm1
               	vmulsd	<rip>, %xmm0, %xmm0 # <addr>
               	vaddsd	%xmm0, %xmm1, %xmm0
               	retq

<generated>:
               	movsd	<rip>, %xmm0 # <addr>
               	retq

<keeps>:
               	subq	$0x38, %rsp
               	leaq	(%rsp), %rax
               	movups	(%rdi), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rdi), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movq	(%rdi), %rax
               	movq	0x8(%rdi), %rcx
               	movq	0x10(%rdi), %rdx
               	movq	0x18(%rdi), %rsi
               	movq	%rax, (%rsp)
               	movq	%rcx, 0x8(%rsp)
               	movq	%rdx, 0x10(%rsp)
               	movq	%rsi, 0x18(%rsp)
               	movq	%rdi, %rsi
               	leaq	(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	xorl	%ecx, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	movsd	0x8(%rsp), %xmm0
               	movq	%xmm0, %rax
               	shrq	$0x3f, %rax
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movsd	0x10(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	seta	%cl
               	movzbq	%cl, %rcx
               	movq	%rcx, %rax
               	addq	$0x38, %rsp
               	retq
               	movq	%rcx, %rax
               	jmp	<addr>

<main>:
               	subq	$0x48, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	leaq	0x30(%rsp), %rdx
               	leaq	<rip>, %rax # <addr>
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rdx)
               	movsd	<rip>, %xmm0 # <addr>
               	leaq	0x50(%rsp), %rdi
               	movl	$0x3e8, %esi            # imm = 0x3E8
               	callq	<addr>
               	movsd	0x50(%rsp), %xmm0
               	vsubsd	<rip>, %xmm0, %xmm0 # <addr>
               	vandpd	<rip>, %xmm0, %xmm1 # <addr>
               	movsd	<rip>, %xmm0 # <addr>
               	comisd	%xmm1, %xmm0
               	seta	%al
               	movzbq	%al, %rax
               	xorl	%ebx, %ebx
               	testq	%rax, %rax
               	je	<addr>
               	movsd	0x58(%rsp), %xmm1
               	vsubsd	<rip>, %xmm1, %xmm1 # <addr>
               	vandpd	<rip>, %xmm1, %xmm1 # <addr>
               	comisd	%xmm1, %xmm0
               	seta	%bl
               	movzbq	%bl, %rbx
               	testl	%ebx, %ebx
               	jne	<addr>
               	movsd	0x50(%rsp), %xmm0
               	movsd	0x58(%rsp), %xmm1
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x2, %al
               	callq	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	leaq	0x50(%rsp), %rdi
               	movl	$0x3, %esi
               	leaq	0x30(%rsp), %rdx
               	callq	<addr>
               	movq	0x50(%rsp), %rbp
               	movq	0x58(%rsp), %r14
               	movq	0x60(%rsp), %r15
               	movq	0x68(%rsp), %r13
               	movsd	<rip>, %xmm0 # <addr>
               	leaq	0x50(%rsp), %rdi
               	xorl	%esi, %esi
               	leaq	0x30(%rsp), %rdx
               	callq	<addr>
               	movsd	0x50(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movq	%rax, %r12
               	shrq	$0x28, %r12
               	movsd	<rip>, %xmm0 # <addr>
               	leaq	0x50(%rsp), %rdi
               	movl	$0x1, %esi
               	leaq	0x30(%rsp), %rdx
               	callq	<addr>
               	movsd	0x50(%rsp), %xmm0
               	imulq	$0x1f, %r12, %rcx
               	movq	%xmm0, %rax
               	shrq	$0x28, %rax
               	leaq	(%rcx,%rax), %r12
               	movsd	<rip>, %xmm0 # <addr>
               	leaq	0x50(%rsp), %rdi
               	movl	$0x2, %esi
               	leaq	0x30(%rsp), %rdx
               	callq	<addr>
               	movsd	0x50(%rsp), %xmm0
               	imulq	$0x1f, %r12, %rcx
               	movq	%xmm0, %rax
               	shrq	$0x28, %rax
               	addq	%rcx, %rax
               	xorq	%rbp, %rax
               	xorq	%r14, %rax
               	xorq	%r15, %rax
               	xorq	%rax, %r13
               	movsd	<rip>, %xmm0 # <addr>
               	movl	$0x3, %edi
               	leaq	0x30(%rsp), %rsi
               	callq	<addr>
               	cmpq	%r13, %rax
               	je	<addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	xorl	%ebx, %ebx
               	movsd	<rip>, %xmm0 # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x3, %esi
               	callq	<addr>
               	ucomisd	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	je	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x3, %esi
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x1, %al
               	callq	<addr>
               	xorl	%ebx, %ebx
               	movl	$0x2a, %edi
               	movl	$0x5, %esi
               	callq	<addr>
               	comisd	<rip>, %xmm0 # <addr>
               	jb	<addr>
               	movsd	<rip>, %xmm1 # <addr>
               	comisd	%xmm0, %xmm1
               	ja	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x1, %al
               	callq	<addr>
               	xorl	%ebx, %ebx
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, 0x50(%rsp)
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, 0x58(%rsp)
               	movss	<rip>, %xmm0 # <addr>
               	cvtss2sd	%xmm0, %xmm0
               	movsd	%xmm0, 0x60(%rsp)
               	movq	$0x1, 0x68(%rsp)
               	leaq	0x50(%rsp), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	xorl	%ebx, %ebx
               	testl	%ebx, %ebx
               	sete	%al
               	movzbq	%al, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
