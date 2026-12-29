
sse41_rounding_dot_products_and_blends_follow_the_sdm.x64:	file format elf64-x86-64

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

<fvalue>:
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %rcx # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3b, %rdx
               	testl	%edx, %edx
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movl	$0xaaaaaaab, %eax       # imm = 0xAAAAAAAB
               	imulq	%rcx, %rax
               	shrq	$0x21, %rax
               	leaq	(%rax,%rax,2), %rax
               	subq	%rax, %rcx
               	shlq	$0x2, %rcx
               	leaq	(%rdx,%rcx), %rax
               	movss	(%rax), %xmm0
               	retq
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3b, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xaaaaaaab, %ecx       # imm = 0xAAAAAAAB
               	imulq	%rax, %rcx
               	shrq	$0x21, %rcx
               	leaq	(%rcx,%rcx,2), %rcx
               	subq	%rcx, %rax
               	shlq	$0x3, %rax
               	addq	%rdx, %rax
               	movsd	(%rax), %xmm0
               	cvtsd2ss	%xmm0, %xmm0
               	retq
               	movq	%rax, %rcx
               	shrq	$0x3e, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x3, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0x18, %rcx, %rcx
               	subq	%rcx, %rax
               	vmovq	(%rdx,%rax,8), %xmm0
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rcx, %xmm0
               	movl	$0x1, %edx
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	andq	$0xf, %rcx
               	shlxq	%rcx, %rdx, %rcx
               	movslq	%ecx, %rcx
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	divsd	%xmm1, %xmm0
               	testb	$0x1, %al
               	je	<addr>
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	jmp	<addr>

<bits_f>:
               	subq	$0x18, %rsp
               	movss	%xmm0, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	addq	$0x18, %rsp
               	retq

<model_round>:
               	movapd	%xmm0, %xmm1
               	movq	%xmm1, %rax
               	movq	%rax, %rcx
               	shrq	$0x34, %rcx
               	andl	$0x7ff, %ecx            # imm = 0x7FF
               	cmpl	$0x7ff, %ecx            # imm = 0x7FF
               	jne	<addr>
               	movabsq	$0x8000000000000, %rcx  # imm = 0x8000000000000
               	xorl	%edx, %edx
               	movabsq	$0xfffffffffffff, %rsi  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rsi
               	testq	%rsi, %rsi
               	cmoveq	%rdx, %rcx
               	orq	%rax, %rcx
               	movq	%rcx, %xmm0
               	retq
               	comisd	<rip>, %xmm1 # <addr>
               	jae	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	comisd	%xmm1, %xmm0
               	jb	<addr>
               	movapd	%xmm1, %xmm0
               	retq
               	cvttsd2si	%xmm1, %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rcx, %xmm0
               	subsd	%xmm0, %xmm1
               	testl	%edi, %edi
               	jne	<addr>
               	comisd	<rip>, %xmm1 # <addr>
               	ja	<addr>
               	ucomisd	<rip>, %xmm1 # <addr>
               	jp	<addr>
               	jne	<addr>
               	testb	$0x1, %cl
               	je	<addr>
               	vaddsd	<rip>, %xmm0, %xmm0 # <addr>
               	xorps	%xmm1, %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	shrq	$0x3f, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	movq	%r11, %xmm0
               	retq
               	xorps	%xmm0, %xmm0
               	jmp	<addr>
               	movsd	<rip>, %xmm2 # <addr>
               	comisd	%xmm1, %xmm2
               	ja	<addr>
               	ucomisd	%xmm2, %xmm1
               	jp	<addr>
               	jne	<addr>
               	testb	$0x1, %cl
               	je	<addr>
               	vsubsd	<rip>, %xmm0, %xmm0 # <addr>
               	jmp	<addr>
               	cmpl	$0x1, %edi
               	jne	<addr>
               	xorps	%xmm2, %xmm2
               	comisd	%xmm1, %xmm2
               	jbe	<addr>
               	vsubsd	<rip>, %xmm0, %xmm0 # <addr>
               	jmp	<addr>
               	cmpl	$0x2, %edi
               	jne	<addr>
               	xorps	%xmm2, %xmm2
               	comisd	%xmm2, %xmm1
               	jbe	<addr>
               	vaddsd	<rip>, %xmm0, %xmm0 # <addr>
               	jmp	<addr>

<check_round_ps>:
               	subq	$0x1f8, %rsp            # imm = 0x1F8
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	callq	<addr>
               	vinsertps	$0xe, %xmm0, %xmm0, %xmm14 # xmm14 = xmm0[0],zero,zero,zero
               	movups	%xmm14, 0x1e8(%rsp)
               	movsd	%xmm0, 0x1f8(%rsp)
               	callq	<addr>
               	vmovd	%xmm0, %r11d
               	movups	0x1e8(%rsp), %xmm14
               	vpinsrd	$0x1, %r11d, %xmm14, %xmm14
               	movups	%xmm14, 0x1d0(%rsp)
               	movsd	%xmm0, 0x1f0(%rsp)
               	callq	<addr>
               	vmovd	%xmm0, %r11d
               	movups	0x1d0(%rsp), %xmm14
               	vpinsrd	$0x2, %r11d, %xmm14, %xmm14
               	movups	%xmm14, 0x1c0(%rsp)
               	movsd	%xmm0, 0x1e8(%rsp)
               	callq	<addr>
               	vmovd	%xmm0, %r11d
               	movups	0x1c0(%rsp), %xmm14
               	vpinsrd	$0x3, %r11d, %xmm14, %xmm14
               	movups	%xmm14, 0x1c0(%rsp)
               	xorl	%ebx, %ebx
               	movsd	0x1f8(%rsp), %xmm1
               	movsd	0x1f8(%rsp), %xmm2
               	movsd	%xmm0, 0x1e0(%rsp)
               	ucomiss	%xmm2, %xmm1
               	jp	<addr>
               	jne	<addr>
               	movsd	0x1f8(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	movsd	0x1f8(%rsp), %xmm1
               	ucomiss	%xmm1, %xmm0
               	setne	%bl
               	movzbq	%bl, %rbx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rbx
               	movsd	0x1f0(%rsp), %xmm0
               	movsd	0x1f0(%rsp), %xmm1
               	ucomiss	%xmm1, %xmm0
               	sete	%cl
               	movzbq	%cl, %rcx
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rcx
               	xorl	%eax, %eax
               	testq	%rcx, %rcx
               	je	<addr>
               	movsd	0x1f0(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	movsd	0x1f0(%rsp), %xmm1
               	ucomiss	%xmm1, %xmm0
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	orl	%eax, %ebx
               	movsd	0x1e8(%rsp), %xmm0
               	movsd	0x1e8(%rsp), %xmm1
               	ucomiss	%xmm1, %xmm0
               	sete	%cl
               	movzbq	%cl, %rcx
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rcx
               	xorl	%eax, %eax
               	testq	%rcx, %rcx
               	je	<addr>
               	movsd	0x1e8(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	movsd	0x1e8(%rsp), %xmm1
               	ucomiss	%xmm1, %xmm0
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	movl	%ebx, %ebp
               	orl	%eax, %ebp
               	movsd	0x1e0(%rsp), %xmm0
               	movsd	0x1e0(%rsp), %xmm1
               	ucomiss	%xmm1, %xmm0
               	sete	%al
               	movzbq	%al, %rax
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rax
               	xorl	%ebx, %ebx
               	testq	%rax, %rax
               	je	<addr>
               	movsd	0x1e0(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	movsd	0x1e0(%rsp), %xmm1
               	ucomiss	%xmm1, %xmm0
               	setne	%bl
               	movzbq	%bl, %rbx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rbx
               	orl	%ebp, %ebx
               	movups	0x1d0(%rsp), %xmm14
               	vmovq	%xmm14, %rax
               	movq	%rax, 0x20(%rsp)
               	movups	0x1c0(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, 0x28(%rsp)
               	movq	$0x0, 0x30(%rsp)
               	movq	$0x0, 0x38(%rsp)
               	movl	<rip>, %eax # <addr>
               	andl	$0xffff9fc0, %eax       # imm = 0xFFFF9FC0
               	orl	$0x2000, %eax           # imm = 0x2000
               	movl	%eax, 0x208(%rsp)
               	leaq	0x208(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x20(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x28(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0x30(%rsp), %rax
               	movq	0x38(%rsp), %rax
               	roundps	$0x0, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0x40(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0x48(%rsp)
               	leaq	0x208(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x208(%rsp), %eax
               	shrq	$0x5, %rax
               	movl	%eax, %ebp
               	andl	$0x1, %ebp
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x208(%rsp)
               	leaq	0x208(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x40(%rsp), %rax
               	vmovq	%rax, %xmm1
               	movq	0x48(%rsp), %rax
               	movapd	%xmm1, %xmm14
               	vpinsrq	$0x1, %rax, %xmm14, %xmm14
               	movups	%xmm14, 0x1b0(%rsp)
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x1a0(%rsp)
               	callq	<addr>
               	movq	%rax, %r14
               	movsd	0x1f8(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	xorl	%edx, %edx
               	cmpl	%eax, %r14d
               	movq	%rdx, %r15
               	cmovneq	%rcx, %r15
               	movups	0x1a0(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %r14
               	movsd	0x1f0(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %r14d
               	cmovneq	%rcx, %r15
               	movups	0x1b0(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %r14
               	movsd	0x1e8(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %r14d
               	cmovneq	%rcx, %r15
               	movups	0x1b0(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %r14
               	movsd	0x1e0(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %r14d
               	cmovneq	%rcx, %r15
               	testl	%ebx, %ebx
               	setne	%al
               	movzbq	%al, %rax
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebp
               	movq	%r15, %rbp
               	cmovneq	%rcx, %rbp
               	movups	0x1d0(%rsp), %xmm14
               	vmovq	%xmm14, %rax
               	movq	%rax, 0x50(%rsp)
               	movups	0x1c0(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	$0x0, 0x68(%rsp)
               	movl	<rip>, %eax # <addr>
               	andl	$0xffff9fc0, %eax       # imm = 0xFFFF9FC0
               	movl	%eax, 0x208(%rsp)
               	leaq	0x208(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x50(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x58(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0x60(%rsp), %rax
               	movq	0x68(%rsp), %rax
               	roundps	$0x1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0x70(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0x78(%rsp)
               	leaq	0x208(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x208(%rsp), %eax
               	shrq	$0x5, %rax
               	movl	%eax, %r14d
               	andl	$0x1, %r14d
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x208(%rsp)
               	leaq	0x208(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x70(%rsp), %rax
               	vmovq	%rax, %xmm1
               	movq	0x78(%rsp), %rax
               	movapd	%xmm1, %xmm14
               	vpinsrq	$0x1, %rax, %xmm14, %xmm14
               	movups	%xmm14, 0x1b0(%rsp)
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x1a0(%rsp)
               	callq	<addr>
               	movq	%rax, %r15
               	movsd	0x1f8(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %r15d
               	movq	%rbp, %r15
               	cmovneq	%rcx, %r15
               	movups	0x1a0(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x1f0(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %r15
               	movups	0x1b0(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x1e8(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %r15
               	movups	0x1b0(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x1e0(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %r15
               	testl	%ebx, %ebx
               	setne	%al
               	movzbq	%al, %rax
               	movl	$0x1, %ecx
               	cmpl	%eax, %r14d
               	movq	%r15, %rbp
               	cmovneq	%rcx, %rbp
               	movups	0x1d0(%rsp), %xmm14
               	vmovq	%xmm14, %rax
               	movq	%rax, 0x80(%rsp)
               	movups	0x1c0(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, 0x88(%rsp)
               	movq	$0x0, 0x90(%rsp)
               	movq	$0x0, 0x98(%rsp)
               	movl	<rip>, %eax # <addr>
               	andl	$0xffff9fc0, %eax       # imm = 0xFFFF9FC0
               	orl	$0x6000, %eax           # imm = 0x6000
               	movl	%eax, 0x208(%rsp)
               	leaq	0x208(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x80(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x88(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0x90(%rsp), %rax
               	movq	0x98(%rsp), %rax
               	roundps	$0x2, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0xa0(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0xa8(%rsp)
               	leaq	0x208(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x208(%rsp), %eax
               	shrq	$0x5, %rax
               	movl	%eax, %r14d
               	andl	$0x1, %r14d
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x208(%rsp)
               	leaq	0x208(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0xa0(%rsp), %rax
               	vmovq	%rax, %xmm1
               	movq	0xa8(%rsp), %rax
               	movapd	%xmm1, %xmm14
               	vpinsrq	$0x1, %rax, %xmm14, %xmm14
               	movups	%xmm14, 0x1b0(%rsp)
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x1a0(%rsp)
               	callq	<addr>
               	movq	%rax, %r15
               	movsd	0x1f8(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %r15d
               	movq	%rbp, %r15
               	cmovneq	%rcx, %r15
               	movups	0x1a0(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x1f0(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %r15
               	movups	0x1b0(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x1e8(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %r15
               	movups	0x1b0(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x1e0(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %r15
               	testl	%ebx, %ebx
               	setne	%al
               	movzbq	%al, %rax
               	movl	$0x1, %ecx
               	cmpl	%eax, %r14d
               	movq	%r15, %rbp
               	cmovneq	%rcx, %rbp
               	movups	0x1d0(%rsp), %xmm14
               	vmovq	%xmm14, %rax
               	movq	%rax, 0xb0(%rsp)
               	movups	0x1c0(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, 0xb8(%rsp)
               	movq	$0x0, 0xc0(%rsp)
               	movq	$0x0, 0xc8(%rsp)
               	movl	<rip>, %eax # <addr>
               	andl	$0xffff9fc0, %eax       # imm = 0xFFFF9FC0
               	orl	$0x4000, %eax           # imm = 0x4000
               	movl	%eax, 0x208(%rsp)
               	leaq	0x208(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0xb0(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0xb8(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0xc0(%rsp), %rax
               	movq	0xc8(%rsp), %rax
               	roundps	$0x3, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0xd0(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0xd8(%rsp)
               	leaq	0x208(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x208(%rsp), %eax
               	shrq	$0x5, %rax
               	movl	%eax, %r14d
               	andl	$0x1, %r14d
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x208(%rsp)
               	leaq	0x208(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0xd0(%rsp), %rax
               	vmovq	%rax, %xmm1
               	movq	0xd8(%rsp), %rax
               	movapd	%xmm1, %xmm14
               	vpinsrq	$0x1, %rax, %xmm14, %xmm14
               	movups	%xmm14, 0x1b0(%rsp)
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x1a0(%rsp)
               	callq	<addr>
               	movq	%rax, %r15
               	movsd	0x1f8(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %r15d
               	movq	%rbp, %r15
               	cmovneq	%rcx, %r15
               	movups	0x1a0(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x1f0(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %r15
               	movups	0x1b0(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x1e8(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %r15
               	movups	0x1b0(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x1e0(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %r15
               	testl	%ebx, %ebx
               	setne	%al
               	movzbq	%al, %rax
               	movl	$0x1, %ecx
               	cmpl	%eax, %r14d
               	movq	%r15, %rbx
               	cmovneq	%rcx, %rbx
               	movups	0x1d0(%rsp), %xmm14
               	vmovq	%xmm14, %rax
               	movq	%rax, 0xe0(%rsp)
               	movups	0x1c0(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, 0xe8(%rsp)
               	movq	$0x0, 0xf0(%rsp)
               	movq	$0x0, 0xf8(%rsp)
               	movl	<rip>, %eax # <addr>
               	andl	$0xffff9fc0, %eax       # imm = 0xFFFF9FC0
               	orl	$0x4000, %eax           # imm = 0x4000
               	movl	%eax, 0x208(%rsp)
               	leaq	0x208(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0xe0(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0xe8(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0xf0(%rsp), %rax
               	movq	0xf8(%rsp), %rax
               	roundps	$0x8, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0x100(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0x108(%rsp)
               	leaq	0x208(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x208(%rsp), %eax
               	shrq	$0x5, %rax
               	movl	%eax, %ebp
               	andl	$0x1, %ebp
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x208(%rsp)
               	leaq	0x208(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x100(%rsp), %rax
               	vmovq	%rax, %xmm1
               	movq	0x108(%rsp), %rax
               	movapd	%xmm1, %xmm14
               	vpinsrq	$0x1, %rax, %xmm14, %xmm14
               	movups	%xmm14, 0x1b0(%rsp)
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x1a0(%rsp)
               	callq	<addr>
               	movq	%rax, %r14
               	movsd	0x1f8(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %r14d
               	movq	%rbx, %r14
               	cmovneq	%rcx, %r14
               	movups	0x1a0(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbx
               	movsd	0x1f0(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebx
               	cmovneq	%rcx, %r14
               	movups	0x1b0(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbx
               	movsd	0x1e8(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebx
               	cmovneq	%rcx, %r14
               	movups	0x1b0(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbx
               	movsd	0x1e0(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebx
               	cmoveq	%r14, %rcx
               	movl	$0x1, %eax
               	testl	%ebp, %ebp
               	movq	%rcx, %rbx
               	cmovneq	%rax, %rbx
               	movups	0x1d0(%rsp), %xmm14
               	vmovq	%xmm14, %rax
               	movq	%rax, 0x110(%rsp)
               	movups	0x1c0(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, 0x118(%rsp)
               	movq	$0x0, 0x120(%rsp)
               	movq	$0x0, 0x128(%rsp)
               	movl	<rip>, %eax # <addr>
               	andl	$0xffff9fc0, %eax       # imm = 0xFFFF9FC0
               	orl	$0x6000, %eax           # imm = 0x6000
               	movl	%eax, 0x208(%rsp)
               	leaq	0x208(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x110(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x118(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0x120(%rsp), %rax
               	movq	0x128(%rsp), %rax
               	roundps	$0x9, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0x130(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0x138(%rsp)
               	leaq	0x208(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x208(%rsp), %eax
               	shrq	$0x5, %rax
               	movl	%eax, %ebp
               	andl	$0x1, %ebp
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x208(%rsp)
               	leaq	0x208(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x130(%rsp), %rax
               	vmovq	%rax, %xmm1
               	movq	0x138(%rsp), %rax
               	movapd	%xmm1, %xmm14
               	vpinsrq	$0x1, %rax, %xmm14, %xmm14
               	movups	%xmm14, 0x1b0(%rsp)
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x1a0(%rsp)
               	callq	<addr>
               	movq	%rax, %r14
               	movsd	0x1f8(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %r14d
               	movq	%rbx, %r14
               	cmovneq	%rcx, %r14
               	movups	0x1a0(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbx
               	movsd	0x1f0(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebx
               	cmovneq	%rcx, %r14
               	movups	0x1b0(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbx
               	movsd	0x1e8(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebx
               	cmovneq	%rcx, %r14
               	movups	0x1b0(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbx
               	movsd	0x1e0(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebx
               	cmoveq	%r14, %rcx
               	movl	$0x1, %eax
               	testl	%ebp, %ebp
               	movq	%rcx, %rbx
               	cmovneq	%rax, %rbx
               	movups	0x1d0(%rsp), %xmm14
               	vmovq	%xmm14, %rax
               	movq	%rax, 0x140(%rsp)
               	movups	0x1c0(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, 0x148(%rsp)
               	movq	$0x0, 0x150(%rsp)
               	movq	$0x0, 0x158(%rsp)
               	movl	<rip>, %eax # <addr>
               	andl	$0xffff9fc0, %eax       # imm = 0xFFFF9FC0
               	movl	%eax, 0x208(%rsp)
               	leaq	0x208(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x140(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x148(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0x150(%rsp), %rax
               	movq	0x158(%rsp), %rax
               	roundps	$0xa, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0x160(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0x168(%rsp)
               	leaq	0x208(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x208(%rsp), %eax
               	shrq	$0x5, %rax
               	movl	%eax, %ebp
               	andl	$0x1, %ebp
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x208(%rsp)
               	leaq	0x208(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x160(%rsp), %rax
               	vmovq	%rax, %xmm1
               	movq	0x168(%rsp), %rax
               	movapd	%xmm1, %xmm14
               	vpinsrq	$0x1, %rax, %xmm14, %xmm14
               	movups	%xmm14, 0x1b0(%rsp)
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x1a0(%rsp)
               	callq	<addr>
               	movq	%rax, %r14
               	movsd	0x1f8(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %r14d
               	movq	%rbx, %r14
               	cmovneq	%rcx, %r14
               	movups	0x1a0(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbx
               	movsd	0x1f0(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebx
               	cmovneq	%rcx, %r14
               	movups	0x1b0(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbx
               	movsd	0x1e8(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebx
               	cmovneq	%rcx, %r14
               	movups	0x1b0(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbx
               	movsd	0x1e0(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebx
               	cmoveq	%r14, %rcx
               	movl	$0x1, %eax
               	testl	%ebp, %ebp
               	movq	%rcx, %rbx
               	cmovneq	%rax, %rbx
               	movups	0x1d0(%rsp), %xmm14
               	vmovq	%xmm14, %rax
               	movq	%rax, 0x170(%rsp)
               	movups	0x1c0(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, 0x178(%rsp)
               	movq	$0x0, 0x180(%rsp)
               	movq	$0x0, 0x188(%rsp)
               	movl	<rip>, %eax # <addr>
               	andl	$0xffff9fc0, %eax       # imm = 0xFFFF9FC0
               	orl	$0x2000, %eax           # imm = 0x2000
               	movl	%eax, 0x208(%rsp)
               	leaq	0x208(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x170(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x178(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0x180(%rsp), %rax
               	movq	0x188(%rsp), %rax
               	roundps	$0xb, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0x190(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0x198(%rsp)
               	leaq	0x208(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x208(%rsp), %eax
               	shrq	$0x5, %rax
               	movl	%eax, %ebp
               	andl	$0x1, %ebp
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x208(%rsp)
               	leaq	0x208(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x190(%rsp), %rax
               	vmovq	%rax, %xmm1
               	movq	0x198(%rsp), %rax
               	movapd	%xmm1, %xmm14
               	vpinsrq	$0x1, %rax, %xmm14, %xmm14
               	movups	%xmm14, 0x1d0(%rsp)
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x1c0(%rsp)
               	callq	<addr>
               	movq	%rax, %r14
               	movsd	0x1f8(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %r14d
               	movq	%rbx, %r14
               	cmovneq	%rcx, %r14
               	movups	0x1c0(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbx
               	movsd	0x1f0(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebx
               	cmovneq	%rcx, %r14
               	movups	0x1d0(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbx
               	movsd	0x1e8(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebx
               	cmovneq	%rcx, %r14
               	movups	0x1d0(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbx
               	movsd	0x1e0(%rsp), %xmm0
               	movss	%xmm0, 0x200(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x200(%rsp)
               	movss	0x200(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%eax, %ebx
               	cmoveq	%r14, %rcx
               	movl	$0x1, %eax
               	testl	%ebp, %ebp
               	cmoveq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x1f8, %rsp            # imm = 0x1F8
               	retq
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x2, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x2, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x2, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x2, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x1, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x1, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x1, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x1, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	xorl	%edi, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	xorl	%edi, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	xorl	%edi, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	xorl	%edi, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x2, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x2, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x2, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x2, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x1, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x1, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x1, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x1, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	xorl	%edi, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	xorl	%edi, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	xorl	%edi, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	xorl	%edi, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x200(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>

<check_round_pd>:
               	subq	$0x168, %rsp            # imm = 0x168
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3b, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	0x178(%rsp), %rdx
               	leaq	<rip>, %rsi # <addr>
               	shrq	$0x20, %rax
               	movl	$0xaaaaaaab, %ecx       # imm = 0xAAAAAAAB
               	imulq	%rax, %rcx
               	shrq	$0x21, %rcx
               	leaq	(%rcx,%rcx,2), %rcx
               	subq	%rcx, %rax
               	shlq	$0x3, %rax
               	addq	%rsi, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rdx)
               	movsd	(%rax), %xmm14
               	movsd	%xmm14, 0x168(%rsp)
               	movsd	0x168(%rsp), %xmm15
               	vmovq	%xmm15, %r11
               	vmovq	%r11, %xmm0
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3b, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	0x178(%rsp), %rdx
               	leaq	<rip>, %rsi # <addr>
               	shrq	$0x20, %rax
               	movl	$0xaaaaaaab, %ecx       # imm = 0xAAAAAAAB
               	imulq	%rax, %rcx
               	shrq	$0x21, %rcx
               	leaq	(%rcx,%rcx,2), %rcx
               	subq	%rcx, %rax
               	shlq	$0x3, %rax
               	addq	%rsi, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rdx)
               	movsd	(%rax), %xmm14
               	movsd	%xmm14, 0x160(%rsp)
               	movsd	0x160(%rsp), %xmm15
               	vmovq	%xmm15, %r11
               	movapd	%xmm0, %xmm14
               	vpinsrq	$0x1, %r11, %xmm14, %xmm14
               	movups	%xmm14, 0x150(%rsp)
               	xorl	%ebx, %ebx
               	movsd	0x168(%rsp), %xmm0
               	movapd	%xmm0, %xmm1
               	ucomisd	%xmm0, %xmm1
               	jp	<addr>
               	jne	<addr>
               	movsd	0x168(%rsp), %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	movsd	0x168(%rsp), %xmm1
               	ucomisd	%xmm1, %xmm0
               	setne	%bl
               	movzbq	%bl, %rbx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rbx
               	movsd	0x160(%rsp), %xmm0
               	movapd	%xmm0, %xmm1
               	movapd	%xmm0, %xmm2
               	ucomisd	%xmm2, %xmm1
               	sete	%cl
               	movzbq	%cl, %rcx
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rcx
               	xorl	%eax, %eax
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x3, %edi
               	callq	<addr>
               	movsd	0x160(%rsp), %xmm1
               	ucomisd	%xmm1, %xmm0
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	orl	%eax, %ebx
               	movups	0x150(%rsp), %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0x20(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0x28(%rsp)
               	movq	$0x0, 0x30(%rsp)
               	movq	$0x0, 0x38(%rsp)
               	movl	<rip>, %eax # <addr>
               	andl	$0xffff9fc0, %eax       # imm = 0xFFFF9FC0
               	orl	$0x6000, %eax           # imm = 0x6000
               	movl	%eax, 0x178(%rsp)
               	leaq	0x178(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x20(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x28(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0x30(%rsp), %rax
               	movq	0x38(%rsp), %rax
               	roundpd	$0x0, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0x40(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0x48(%rsp)
               	leaq	0x178(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x178(%rsp), %eax
               	shrq	$0x5, %rax
               	movl	%eax, %ebp
               	andl	$0x1, %ebp
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x178(%rsp)
               	leaq	0x178(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x40(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x48(%rsp), %rax
               	movapd	%xmm0, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovapd	%xmm1, %xmm0
               	movq	%xmm0, %r14
               	movsd	0x168(%rsp), %xmm0
               	movups	%xmm1, 0x140(%rsp)
               	xorl	%edi, %edi
               	callq	<addr>
               	movups	0x140(%rsp), %xmm1
               	movq	%xmm0, %rax
               	movl	$0x2, %ecx
               	xorl	%edx, %edx
               	cmpq	%rax, %r14
               	movq	%rdx, %r14
               	cmovneq	%rcx, %r14
               	vpermilpd	$0x1, %xmm1, %xmm0 # xmm0 = xmm1[1,0]
               	movq	%xmm0, %r15
               	movsd	0x160(%rsp), %xmm0
               	xorl	%edi, %edi
               	callq	<addr>
               	movq	%xmm0, %rax
               	movl	$0x2, %ecx
               	cmpq	%rax, %r15
               	cmoveq	%r14, %rcx
               	testl	%ebx, %ebx
               	setne	%al
               	movzbq	%al, %rax
               	movl	$0x2, %edx
               	cmpl	%eax, %ebp
               	movq	%rcx, %rbp
               	cmovneq	%rdx, %rbp
               	movups	0x150(%rsp), %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0x50(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	$0x0, 0x68(%rsp)
               	movl	<rip>, %eax # <addr>
               	andl	$0xffff9fc0, %eax       # imm = 0xFFFF9FC0
               	orl	$0x4000, %eax           # imm = 0x4000
               	movl	%eax, 0x178(%rsp)
               	leaq	0x178(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x50(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x58(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0x60(%rsp), %rax
               	movq	0x68(%rsp), %rax
               	roundpd	$0x1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0x70(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0x78(%rsp)
               	leaq	0x178(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x178(%rsp), %eax
               	shrq	$0x5, %rax
               	movl	%eax, %r14d
               	andl	$0x1, %r14d
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x178(%rsp)
               	leaq	0x178(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x70(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x78(%rsp), %rax
               	movapd	%xmm0, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovapd	%xmm1, %xmm0
               	movq	%xmm0, %r15
               	movsd	0x168(%rsp), %xmm0
               	movups	%xmm1, 0x140(%rsp)
               	movl	$0x1, %edi
               	callq	<addr>
               	movups	0x140(%rsp), %xmm1
               	movq	%xmm0, %rax
               	movl	$0x2, %ecx
               	cmpq	%rax, %r15
               	cmovneq	%rcx, %rbp
               	vpermilpd	$0x1, %xmm1, %xmm0 # xmm0 = xmm1[1,0]
               	movq	%xmm0, %r15
               	movsd	0x160(%rsp), %xmm0
               	movl	$0x1, %edi
               	callq	<addr>
               	movq	%xmm0, %rax
               	movl	$0x2, %ecx
               	cmpq	%rax, %r15
               	cmoveq	%rbp, %rcx
               	testl	%ebx, %ebx
               	setne	%al
               	movzbq	%al, %rax
               	movl	$0x2, %edx
               	cmpl	%eax, %r14d
               	movq	%rcx, %rbp
               	cmovneq	%rdx, %rbp
               	movups	0x150(%rsp), %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0x80(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0x88(%rsp)
               	movq	$0x0, 0x90(%rsp)
               	movq	$0x0, 0x98(%rsp)
               	movl	<rip>, %eax # <addr>
               	andl	$0xffff9fc0, %eax       # imm = 0xFFFF9FC0
               	orl	$0x2000, %eax           # imm = 0x2000
               	movl	%eax, 0x178(%rsp)
               	leaq	0x178(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x80(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x88(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0x90(%rsp), %rax
               	movq	0x98(%rsp), %rax
               	roundpd	$0x2, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0xa0(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0xa8(%rsp)
               	leaq	0x178(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x178(%rsp), %eax
               	shrq	$0x5, %rax
               	movl	%eax, %r14d
               	andl	$0x1, %r14d
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x178(%rsp)
               	leaq	0x178(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0xa0(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0xa8(%rsp), %rax
               	movapd	%xmm0, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovapd	%xmm1, %xmm0
               	movq	%xmm0, %r15
               	movsd	0x168(%rsp), %xmm0
               	movups	%xmm1, 0x140(%rsp)
               	movl	$0x2, %edi
               	callq	<addr>
               	movups	0x140(%rsp), %xmm1
               	movq	%xmm0, %rax
               	movl	$0x2, %ecx
               	cmpq	%rax, %r15
               	cmovneq	%rcx, %rbp
               	vpermilpd	$0x1, %xmm1, %xmm0 # xmm0 = xmm1[1,0]
               	movq	%xmm0, %r15
               	movsd	0x160(%rsp), %xmm0
               	movl	$0x2, %edi
               	callq	<addr>
               	movq	%xmm0, %rax
               	movl	$0x2, %ecx
               	cmpq	%rax, %r15
               	cmoveq	%rbp, %rcx
               	testl	%ebx, %ebx
               	setne	%al
               	movzbq	%al, %rax
               	movl	$0x2, %edx
               	cmpl	%eax, %r14d
               	movq	%rcx, %rbp
               	cmovneq	%rdx, %rbp
               	movups	0x150(%rsp), %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0xb0(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0xb8(%rsp)
               	movq	$0x0, 0xc0(%rsp)
               	movq	$0x0, 0xc8(%rsp)
               	movl	<rip>, %eax # <addr>
               	andl	$0xffff9fc0, %eax       # imm = 0xFFFF9FC0
               	movl	%eax, 0x178(%rsp)
               	leaq	0x178(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0xb0(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0xb8(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0xc0(%rsp), %rax
               	movq	0xc8(%rsp), %rax
               	roundpd	$0x3, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0xd0(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0xd8(%rsp)
               	leaq	0x178(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x178(%rsp), %eax
               	shrq	$0x5, %rax
               	movl	%eax, %r14d
               	andl	$0x1, %r14d
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x178(%rsp)
               	leaq	0x178(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0xd0(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0xd8(%rsp), %rax
               	movapd	%xmm0, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovapd	%xmm1, %xmm0
               	movq	%xmm0, %r15
               	movsd	0x168(%rsp), %xmm0
               	movups	%xmm1, 0x140(%rsp)
               	movl	$0x3, %edi
               	callq	<addr>
               	movups	0x140(%rsp), %xmm1
               	movq	%xmm0, %rax
               	movl	$0x2, %ecx
               	cmpq	%rax, %r15
               	cmovneq	%rcx, %rbp
               	vpermilpd	$0x1, %xmm1, %xmm0 # xmm0 = xmm1[1,0]
               	movq	%xmm0, %r15
               	movsd	0x160(%rsp), %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	movq	%xmm0, %rax
               	movl	$0x2, %ecx
               	cmpq	%rax, %r15
               	cmoveq	%rbp, %rcx
               	testl	%ebx, %ebx
               	setne	%al
               	movzbq	%al, %rax
               	movl	$0x2, %edx
               	cmpl	%eax, %r14d
               	movq	%rcx, %rbx
               	cmovneq	%rdx, %rbx
               	movups	0x150(%rsp), %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0xe0(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0xe8(%rsp)
               	movq	$0x0, 0xf0(%rsp)
               	movq	$0x0, 0xf8(%rsp)
               	movl	<rip>, %eax # <addr>
               	andl	$0xffff9fc0, %eax       # imm = 0xFFFF9FC0
               	movl	%eax, 0x178(%rsp)
               	leaq	0x178(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0xe0(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0xe8(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0xf0(%rsp), %rax
               	movq	0xf8(%rsp), %rax
               	roundpd	$0x9, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0x100(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0x108(%rsp)
               	leaq	0x178(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x178(%rsp), %eax
               	shrq	$0x5, %rax
               	movl	%eax, %ebp
               	andl	$0x1, %ebp
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x178(%rsp)
               	leaq	0x178(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x100(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x108(%rsp), %rax
               	movapd	%xmm0, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovapd	%xmm1, %xmm0
               	movq	%xmm0, %r14
               	movsd	0x168(%rsp), %xmm0
               	movups	%xmm1, 0x140(%rsp)
               	movl	$0x1, %edi
               	callq	<addr>
               	movups	0x140(%rsp), %xmm1
               	movq	%xmm0, %rax
               	movl	$0x2, %ecx
               	cmpq	%rax, %r14
               	cmovneq	%rcx, %rbx
               	vpermilpd	$0x1, %xmm1, %xmm0 # xmm0 = xmm1[1,0]
               	movq	%xmm0, %r14
               	movsd	0x160(%rsp), %xmm0
               	movl	$0x1, %edi
               	callq	<addr>
               	movq	%xmm0, %rax
               	movl	$0x2, %ecx
               	cmpq	%rax, %r14
               	cmoveq	%rbx, %rcx
               	movl	$0x2, %eax
               	testl	%ebp, %ebp
               	movq	%rcx, %rbx
               	cmovneq	%rax, %rbx
               	movups	0x150(%rsp), %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0x110(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0x118(%rsp)
               	movq	$0x0, 0x120(%rsp)
               	movq	$0x0, 0x128(%rsp)
               	movl	<rip>, %eax # <addr>
               	andl	$0xffff9fc0, %eax       # imm = 0xFFFF9FC0
               	movl	%eax, 0x178(%rsp)
               	leaq	0x178(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x110(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x118(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0x120(%rsp), %rax
               	movq	0x128(%rsp), %rax
               	roundpd	$0xa, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0x130(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0x138(%rsp)
               	leaq	0x178(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x178(%rsp), %eax
               	shrq	$0x5, %rax
               	movl	%eax, %ebp
               	andl	$0x1, %ebp
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x178(%rsp)
               	leaq	0x178(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x130(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x138(%rsp), %rax
               	movapd	%xmm0, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovapd	%xmm1, %xmm0
               	movq	%xmm0, %r14
               	movsd	0x168(%rsp), %xmm0
               	movups	%xmm1, 0x140(%rsp)
               	movl	$0x2, %edi
               	callq	<addr>
               	movups	0x140(%rsp), %xmm1
               	movq	%xmm0, %rax
               	movl	$0x2, %ecx
               	cmpq	%rax, %r14
               	cmovneq	%rcx, %rbx
               	vpermilpd	$0x1, %xmm1, %xmm0 # xmm0 = xmm1[1,0]
               	movq	%xmm0, %r14
               	movsd	0x160(%rsp), %xmm0
               	movl	$0x2, %edi
               	callq	<addr>
               	movq	%xmm0, %rax
               	movl	$0x2, %ecx
               	cmpq	%rax, %r14
               	cmoveq	%rbx, %rcx
               	movl	$0x2, %eax
               	testl	%ebp, %ebp
               	cmoveq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x168, %rsp            # imm = 0x168
               	retq
               	movq	%rax, %rcx
               	shrq	$0x3e, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x3, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0x18, %rcx, %rcx
               	subq	%rcx, %rax
               	vmovq	(%rdx,%rax,8), %xmm14
               	movsd	%xmm14, 0x160(%rsp)
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	movl	$0x1, %edx
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	andq	$0xf, %rcx
               	shlxq	%rcx, %rdx, %rcx
               	movslq	%ecx, %rcx
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rcx, %xmm2
               	vdivsd	%xmm2, %xmm1, %xmm14
               	movsd	%xmm14, 0x160(%rsp)
               	testb	$0x1, %al
               	je	<addr>
               	movsd	0x160(%rsp), %xmm14
               	vxorpd	<rip>, %xmm14, %xmm14 # <addr>
               	movsd	%xmm14, 0x160(%rsp)
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0x3e, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x3, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0x18, %rcx, %rcx
               	subq	%rcx, %rax
               	vmovq	(%rdx,%rax,8), %xmm14
               	movsd	%xmm14, 0x168(%rsp)
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rcx, %xmm0
               	movl	$0x1, %edx
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	andq	$0xf, %rcx
               	shlxq	%rcx, %rdx, %rcx
               	movslq	%ecx, %rcx
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	vdivsd	%xmm1, %xmm0, %xmm14
               	movsd	%xmm14, 0x168(%rsp)
               	testb	$0x1, %al
               	je	<addr>
               	movsd	0x168(%rsp), %xmm14
               	vxorpd	<rip>, %xmm14, %xmm14 # <addr>
               	movsd	%xmm14, 0x168(%rsp)
               	jmp	<addr>

<check_round_scalar>:
               	subq	$0xc8, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	callq	<addr>
               	vinsertps	$0x0, %xmm0, %xmm0, %xmm14 # xmm14 = xmm0[0,1,2,3]
               	movups	%xmm14, 0xb0(%rsp)
               	callq	<addr>
               	vinsertps	$0x0, %xmm0, %xmm0, %xmm14 # xmm14 = xmm0[0,1,2,3]
               	movups	%xmm14, 0x90(%rsp)
               	movsd	%xmm0, 0xa0(%rsp)
               	callq	<addr>
               	vmovd	%xmm0, %r11d
               	movups	0xb0(%rsp), %xmm14
               	vpinsrd	$0x1, %r11d, %xmm14, %xmm14
               	movups	%xmm14, 0xb0(%rsp)
               	movsd	%xmm0, 0x20(%rsp)
               	callq	<addr>
               	vmovd	%xmm0, %r11d
               	movups	0x90(%rsp), %xmm14
               	vpinsrd	$0x1, %r11d, %xmm14, %xmm14
               	movups	%xmm14, 0x90(%rsp)
               	movsd	%xmm0, 0x48(%rsp)
               	callq	<addr>
               	vmovd	%xmm0, %r11d
               	movups	0xb0(%rsp), %xmm14
               	vpinsrd	$0x2, %r11d, %xmm14, %xmm14
               	movups	%xmm14, 0xb0(%rsp)
               	movsd	%xmm0, 0x30(%rsp)
               	callq	<addr>
               	vmovd	%xmm0, %r11d
               	movups	0x90(%rsp), %xmm14
               	vpinsrd	$0x2, %r11d, %xmm14, %xmm14
               	movups	%xmm14, 0x90(%rsp)
               	movsd	%xmm0, 0x40(%rsp)
               	callq	<addr>
               	vmovd	%xmm0, %r11d
               	movups	0xb0(%rsp), %xmm14
               	vpinsrd	$0x3, %r11d, %xmm14, %xmm14
               	movups	%xmm14, 0x70(%rsp)
               	movsd	%xmm0, 0x28(%rsp)
               	callq	<addr>
               	vmovd	%xmm0, %r11d
               	movups	0x90(%rsp), %xmm14
               	vpinsrd	$0x3, %r11d, %xmm14, %xmm14
               	movups	%xmm14, 0x90(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movsd	%xmm0, 0x38(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x3b, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xaaaaaaab, %ecx       # imm = 0xAAAAAAAB
               	imulq	%rax, %rcx
               	shrq	$0x21, %rcx
               	leaq	(%rcx,%rcx,2), %rcx
               	subq	%rcx, %rax
               	shlq	$0x3, %rax
               	addq	%rdx, %rax
               	movsd	(%rax), %xmm0
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3b, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xaaaaaaab, %ecx       # imm = 0xAAAAAAAB
               	imulq	%rax, %rcx
               	shrq	$0x21, %rcx
               	leaq	(%rcx,%rcx,2), %rcx
               	subq	%rcx, %rax
               	shlq	$0x3, %rax
               	addq	%rdx, %rax
               	movsd	(%rax), %xmm14
               	movsd	%xmm14, 0xb8(%rsp)
               	movsd	0xb8(%rsp), %xmm15
               	vmovq	%xmm15, %r11
               	vmovq	%r11, %xmm1
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3b, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xaaaaaaab, %ecx       # imm = 0xAAAAAAAB
               	imulq	%rax, %rcx
               	shrq	$0x21, %rcx
               	leaq	(%rcx,%rcx,2), %rcx
               	subq	%rcx, %rax
               	shlq	$0x3, %rax
               	addq	%rdx, %rax
               	movsd	(%rax), %xmm14
               	movsd	%xmm14, 0xb0(%rsp)
               	movsd	0xb0(%rsp), %xmm15
               	vmovq	%xmm15, %r11
               	movapd	%xmm0, %xmm14
               	vpinsrq	$0x1, %r11, %xmm14, %xmm14
               	movups	%xmm14, 0x50(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3b, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xaaaaaaab, %ecx       # imm = 0xAAAAAAAB
               	imulq	%rax, %rcx
               	shrq	$0x21, %rcx
               	leaq	(%rcx,%rcx,2), %rcx
               	subq	%rcx, %rax
               	shlq	$0x3, %rax
               	addq	%rdx, %rax
               	movsd	(%rax), %xmm14
               	movsd	%xmm14, 0xa8(%rsp)
               	movsd	0xa8(%rsp), %xmm15
               	vmovq	%xmm15, %r11
               	movapd	%xmm1, %xmm14
               	vpinsrq	$0x1, %r11, %xmm14, %xmm14
               	movups	%xmm14, 0x80(%rsp)
               	movups	0x70(%rsp), %xmm14
               	movups	0x90(%rsp), %xmm15
               	vroundss	$0x3, %xmm15, %xmm14, %xmm1
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x60(%rsp)
               	callq	<addr>
               	movq	%rax, %rbx
               	movsd	0xa0(%rsp), %xmm0
               	movss	%xmm0, 0xc0(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0xc0(%rsp)
               	movss	0xc0(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %ebx
               	setne	%bl
               	movzbq	%bl, %rbx
               	movups	0x60(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x20(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %ebp
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movups	0x60(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x30(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %ebp
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movups	0x60(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x28(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %ebp
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movups	0x50(%rsp), %xmm14
               	movups	0x80(%rsp), %xmm15
               	vroundsd	$0x2, %xmm15, %xmm14, %xmm1
               	vmovapd	%xmm1, %xmm0
               	movq	%xmm0, %rbp
               	movsd	0xb8(%rsp), %xmm0
               	movups	%xmm1, 0x10(%rsp)
               	movl	$0x2, %edi
               	callq	<addr>
               	movups	0x10(%rsp), %xmm1
               	movq	%xmm0, %rax
               	cmpq	%rax, %rbp
               	movl	$0x1, %eax
               	jne	<addr>
               	vpermilpd	$0x1, %xmm1, %xmm0 # xmm0 = xmm1[1,0]
               	movq	%xmm0, %rax
               	movsd	0xb0(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	cmpq	%rcx, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movups	0x90(%rsp), %xmm14
               	roundps	$0x1, %xmm14, %xmm1
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x60(%rsp)
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0xa0(%rsp), %xmm0
               	movss	%xmm0, 0xc0(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0xc0(%rsp)
               	movss	0xc0(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %ebp
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movups	0x60(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x48(%rsp), %xmm0
               	movss	%xmm0, 0xc0(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0xc0(%rsp)
               	movss	0xc0(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %ebp
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movups	0x60(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x40(%rsp), %xmm0
               	movss	%xmm0, 0xc0(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0xc0(%rsp)
               	movss	0xc0(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %ebp
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movups	0x60(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x38(%rsp), %xmm0
               	movss	%xmm0, 0xc0(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0xc0(%rsp)
               	movss	0xc0(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %ebp
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movups	0x90(%rsp), %xmm14
               	roundps	$0x2, %xmm14, %xmm1
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x60(%rsp)
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0xa0(%rsp), %xmm0
               	movss	%xmm0, 0xc0(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0xc0(%rsp)
               	movss	0xc0(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %ebp
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movups	0x60(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x48(%rsp), %xmm0
               	movss	%xmm0, 0xc0(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0xc0(%rsp)
               	movss	0xc0(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %ebp
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movups	0x60(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x40(%rsp), %xmm0
               	movss	%xmm0, 0xc0(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0xc0(%rsp)
               	movss	0xc0(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %ebp
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movups	0x60(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x38(%rsp), %xmm0
               	movss	%xmm0, 0xc0(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0xc0(%rsp)
               	movss	0xc0(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %ebp
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movups	0x80(%rsp), %xmm14
               	roundpd	$0x1, %xmm14, %xmm0
               	movq	%xmm0, %rbp
               	movsd	0xb8(%rsp), %xmm0
               	movl	$0x1, %edi
               	callq	<addr>
               	movq	%xmm0, %rax
               	cmpq	%rax, %rbp
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movups	0x80(%rsp), %xmm14
               	roundpd	$0x2, %xmm14, %xmm0
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	movq	%xmm0, %rbp
               	movsd	0xa8(%rsp), %xmm0
               	movl	$0x2, %edi
               	callq	<addr>
               	movq	%xmm0, %rax
               	cmpq	%rax, %rbp
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movups	0x70(%rsp), %xmm14
               	movups	0x90(%rsp), %xmm15
               	vroundss	$0x1, %xmm15, %xmm14, %xmm1
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x60(%rsp)
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0xa0(%rsp), %xmm0
               	movss	%xmm0, 0xc0(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0xc0(%rsp)
               	movss	0xc0(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %ebp
               	movl	$0x1, %eax
               	jne	<addr>
               	movups	0x60(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x28(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %ebp
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movups	0x70(%rsp), %xmm14
               	movups	0x90(%rsp), %xmm15
               	vroundss	$0x2, %xmm15, %xmm14, %xmm1
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x90(%rsp)
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0xa0(%rsp), %xmm0
               	movss	%xmm0, 0xc0(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0xc0(%rsp)
               	movss	0xc0(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %ebp
               	movl	$0x1, %eax
               	jne	<addr>
               	movups	0x90(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x30(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %ebp
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movups	0x50(%rsp), %xmm14
               	movups	0x80(%rsp), %xmm15
               	vroundsd	$0x1, %xmm15, %xmm14, %xmm1
               	vmovapd	%xmm1, %xmm0
               	movq	%xmm0, %rbp
               	movsd	0xb8(%rsp), %xmm0
               	movups	%xmm1, 0x10(%rsp)
               	movl	$0x1, %edi
               	callq	<addr>
               	movups	0x10(%rsp), %xmm1
               	movq	%xmm0, %rax
               	cmpq	%rax, %rbp
               	movl	$0x1, %eax
               	jne	<addr>
               	vpermilpd	$0x1, %xmm1, %xmm0 # xmm0 = xmm1[1,0]
               	movq	%xmm0, %rax
               	movsd	0xb0(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	cmpq	%rcx, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movups	0x50(%rsp), %xmm14
               	movups	0x80(%rsp), %xmm15
               	vroundsd	$0x2, %xmm15, %xmm14, %xmm1
               	vmovapd	%xmm1, %xmm0
               	movq	%xmm0, %rbp
               	movsd	0xb8(%rsp), %xmm0
               	movups	%xmm1, 0x10(%rsp)
               	movl	$0x2, %edi
               	callq	<addr>
               	movups	0x10(%rsp), %xmm1
               	movq	%xmm0, %rax
               	cmpq	%rax, %rbp
               	movl	$0x1, %eax
               	jne	<addr>
               	vpermilpd	$0x1, %xmm1, %xmm0 # xmm0 = xmm1[1,0]
               	movq	%xmm0, %rax
               	movsd	0xb0(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	cmpq	%rcx, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rbx, %rax
               	movl	$0x4, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	addq	$0xc8, %rsp
               	retq
               	movss	0xc0(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x2, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0xc0(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x1, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0xc0(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x2, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0xc0(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x2, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0xc0(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x2, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0xc0(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x2, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0xc0(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x1, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0xc0(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x1, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0xc0(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x1, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0xc0(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x1, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0xc0(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0x3e, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x3, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0x18, %rcx, %rcx
               	subq	%rcx, %rax
               	vmovq	(%rdx,%rax,8), %xmm14
               	movsd	%xmm14, 0xa8(%rsp)
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rcx, %xmm0
               	movl	$0x1, %edx
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	andq	$0xf, %rcx
               	shlxq	%rcx, %rdx, %rcx
               	movslq	%ecx, %rcx
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rcx, %xmm2
               	vdivsd	%xmm2, %xmm0, %xmm14
               	movsd	%xmm14, 0xa8(%rsp)
               	testb	$0x1, %al
               	je	<addr>
               	movsd	0xa8(%rsp), %xmm14
               	vxorpd	<rip>, %xmm14, %xmm14 # <addr>
               	movsd	%xmm14, 0xa8(%rsp)
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0x3e, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x3, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0x18, %rcx, %rcx
               	subq	%rcx, %rax
               	vmovq	(%rdx,%rax,8), %xmm14
               	movsd	%xmm14, 0xb0(%rsp)
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rcx, %xmm2
               	movl	$0x1, %edx
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	andq	$0xf, %rcx
               	shlxq	%rcx, %rdx, %rcx
               	movslq	%ecx, %rcx
               	xorps	%xmm3, %xmm3
               	cvtsi2sd	%rcx, %xmm3
               	vdivsd	%xmm3, %xmm2, %xmm14
               	movsd	%xmm14, 0xb0(%rsp)
               	testb	$0x1, %al
               	je	<addr>
               	movsd	0xb0(%rsp), %xmm14
               	vxorpd	<rip>, %xmm14, %xmm14 # <addr>
               	movsd	%xmm14, 0xb0(%rsp)
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0x3e, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x3, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0x18, %rcx, %rcx
               	subq	%rcx, %rax
               	vmovq	(%rdx,%rax,8), %xmm14
               	movsd	%xmm14, 0xb8(%rsp)
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	movl	$0x1, %edx
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	andq	$0xf, %rcx
               	shlxq	%rcx, %rdx, %rcx
               	movslq	%ecx, %rcx
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rcx, %xmm2
               	vdivsd	%xmm2, %xmm1, %xmm14
               	movsd	%xmm14, 0xb8(%rsp)
               	testb	$0x1, %al
               	je	<addr>
               	movsd	0xb8(%rsp), %xmm14
               	vxorpd	<rip>, %xmm14, %xmm14 # <addr>
               	movsd	%xmm14, 0xb8(%rsp)
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0x3e, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x3, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0x18, %rcx, %rcx
               	subq	%rcx, %rax
               	vmovq	(%rdx,%rax,8), %xmm0
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rcx, %xmm0
               	movl	$0x1, %edx
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	andq	$0xf, %rcx
               	shlxq	%rcx, %rdx, %rcx
               	movslq	%ecx, %rcx
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	divsd	%xmm1, %xmm0
               	testb	$0x1, %al
               	je	<addr>
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	jmp	<addr>

<check_current_direction>:
               	subq	$0x170, %rsp            # imm = 0x170
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%rbp
               	pushq	%rbx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3b, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	0x188(%rsp), %rdx
               	leaq	<rip>, %rsi # <addr>
               	shrq	$0x20, %rax
               	movl	$0xaaaaaaab, %ecx       # imm = 0xAAAAAAAB
               	imulq	%rax, %rcx
               	shrq	$0x21, %rcx
               	leaq	(%rcx,%rcx,2), %rcx
               	subq	%rcx, %rax
               	shlq	$0x3, %rax
               	addq	%rsi, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rdx)
               	movsd	(%rax), %xmm14
               	movsd	%xmm14, 0x138(%rsp)
               	movsd	0x138(%rsp), %xmm15
               	vmovq	%xmm15, %r11
               	vmovq	%r11, %xmm0
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3b, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	0x188(%rsp), %rdx
               	leaq	<rip>, %rsi # <addr>
               	shrq	$0x20, %rax
               	movl	$0xaaaaaaab, %ecx       # imm = 0xAAAAAAAB
               	imulq	%rax, %rcx
               	shrq	$0x21, %rcx
               	leaq	(%rcx,%rcx,2), %rcx
               	subq	%rcx, %rax
               	shlq	$0x3, %rax
               	addq	%rsi, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rdx)
               	movsd	(%rax), %xmm14
               	movsd	%xmm14, 0x130(%rsp)
               	movsd	0x130(%rsp), %xmm15
               	vmovq	%xmm15, %r11
               	movapd	%xmm0, %xmm14
               	vpinsrq	$0x1, %r11, %xmm14, %xmm14
               	movups	%xmm14, 0x100(%rsp)
               	callq	<addr>
               	vinsertps	$0xe, %xmm0, %xmm0, %xmm14 # xmm14 = xmm0[0],zero,zero,zero
               	movups	%xmm14, 0x170(%rsp)
               	movsd	%xmm0, 0x128(%rsp)
               	callq	<addr>
               	vmovd	%xmm0, %r11d
               	movups	0x170(%rsp), %xmm14
               	vpinsrd	$0x1, %r11d, %xmm14, %xmm14
               	movups	%xmm14, 0x170(%rsp)
               	movsd	%xmm0, 0x158(%rsp)
               	callq	<addr>
               	vmovd	%xmm0, %r11d
               	movups	0x170(%rsp), %xmm14
               	vpinsrd	$0x2, %r11d, %xmm14, %xmm14
               	movups	%xmm14, 0x160(%rsp)
               	movsd	%xmm0, 0x150(%rsp)
               	callq	<addr>
               	vmovd	%xmm0, %r11d
               	movups	0x160(%rsp), %xmm14
               	vpinsrd	$0x3, %r11d, %xmm14, %xmm14
               	movups	%xmm14, 0x160(%rsp)
               	xorl	%ebx, %ebx
               	movsd	0x128(%rsp), %xmm1
               	movapd	%xmm1, %xmm2
               	movsd	%xmm0, 0x120(%rsp)
               	ucomiss	%xmm1, %xmm2
               	jp	<addr>
               	jne	<addr>
               	movsd	0x128(%rsp), %xmm0
               	movss	%xmm0, 0x180(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x180(%rsp)
               	movss	0x180(%rsp), %xmm0
               	movsd	0x128(%rsp), %xmm1
               	ucomiss	%xmm1, %xmm0
               	setne	%bl
               	movzbq	%bl, %rbx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rbx
               	movsd	0x158(%rsp), %xmm0
               	movapd	%xmm0, %xmm1
               	movapd	%xmm0, %xmm2
               	ucomiss	%xmm2, %xmm1
               	sete	%cl
               	movzbq	%cl, %rcx
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rcx
               	xorl	%eax, %eax
               	testq	%rcx, %rcx
               	je	<addr>
               	movss	%xmm0, 0x180(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x180(%rsp)
               	movss	0x180(%rsp), %xmm0
               	movsd	0x158(%rsp), %xmm1
               	ucomiss	%xmm1, %xmm0
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	orl	%eax, %ebx
               	movsd	0x150(%rsp), %xmm0
               	movapd	%xmm0, %xmm1
               	movapd	%xmm0, %xmm2
               	ucomiss	%xmm2, %xmm1
               	sete	%cl
               	movzbq	%cl, %rcx
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rcx
               	xorl	%eax, %eax
               	testq	%rcx, %rcx
               	je	<addr>
               	movss	%xmm0, 0x180(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x180(%rsp)
               	movss	0x180(%rsp), %xmm0
               	movsd	0x150(%rsp), %xmm1
               	ucomiss	%xmm1, %xmm0
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	orl	%eax, %ebx
               	movsd	0x120(%rsp), %xmm0
               	movapd	%xmm0, %xmm1
               	movapd	%xmm0, %xmm2
               	ucomiss	%xmm2, %xmm1
               	sete	%al
               	movzbq	%al, %rax
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rax
               	xorl	%r14d, %r14d
               	testq	%rax, %rax
               	je	<addr>
               	movss	%xmm0, 0x180(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x180(%rsp)
               	movss	0x180(%rsp), %xmm0
               	movsd	0x120(%rsp), %xmm1
               	ucomiss	%xmm1, %xmm0
               	setne	%r14b
               	movzbq	%r14b, %r14
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r14
               	orl	%ebx, %r14d
               	xorl	%ebx, %ebx
               	xorl	%ebp, %ebp
               	movups	0x170(%rsp), %xmm14
               	vmovq	%xmm14, %rax
               	movq	%rax, 0x30(%rsp)
               	movups	0x160(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, 0x38(%rsp)
               	movq	$0x0, 0x40(%rsp)
               	movq	$0x0, 0x48(%rsp)
               	movl	<rip>, %eax # <addr>
               	andl	$0xffff9fc0, %eax       # imm = 0xFFFF9FC0
               	movl	%ebx, %ecx
               	shll	$0xd, %ecx
               	orl	%ecx, %eax
               	movl	%eax, 0x188(%rsp)
               	leaq	0x188(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x30(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x38(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0x40(%rsp), %rax
               	movq	0x48(%rsp), %rax
               	roundps	$0x4, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0x50(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0x58(%rsp)
               	leaq	0x188(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x188(%rsp), %eax
               	shrq	$0x5, %rax
               	movl	%eax, %r15d
               	andl	$0x1, %r15d
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x188(%rsp)
               	leaq	0x188(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x50(%rsp), %rax
               	vmovq	%rax, %xmm1
               	movq	0x58(%rsp), %rax
               	movapd	%xmm1, %xmm14
               	vpinsrq	$0x1, %rax, %xmm14, %xmm14
               	movups	%xmm14, 0x140(%rsp)
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x110(%rsp)
               	callq	<addr>
               	movq	%rax, %r13
               	movsd	0x128(%rsp), %xmm0
               	movss	%xmm0, 0x180(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x180(%rsp)
               	movss	0x180(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %r13d
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbp
               	movups	0x110(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %r13
               	movsd	0x158(%rsp), %xmm0
               	movss	%xmm0, 0x180(%rsp)
               	nopl	(%rax,%rax)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x180(%rsp)
               	movss	0x180(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %r13d
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbp
               	movups	0x140(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %r13
               	movsd	0x150(%rsp), %xmm0
               	movss	%xmm0, 0x180(%rsp)
               	nopl	(%rax,%rax)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x180(%rsp)
               	movss	0x180(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %r13d
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbp
               	movups	0x140(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %r13
               	movsd	0x120(%rsp), %xmm0
               	movss	%xmm0, 0x180(%rsp)
               	nopl	(%rax,%rax)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x180(%rsp)
               	movss	0x180(%rsp), %xmm0
               	callq	<addr>
               	cmpl	%eax, %r13d
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rbp, %rax
               	cmpl	%r14d, %r15d
               	setne	%cl
               	movzbq	%cl, %rcx
               	movq	%rax, %rbp
               	orq	%rcx, %rbp
               	movups	0x170(%rsp), %xmm14
               	vmovq	%xmm14, %rax
               	movq	%rax, 0x60(%rsp)
               	movups	0x160(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, 0x68(%rsp)
               	movq	$0x0, 0x70(%rsp)
               	movq	$0x0, 0x78(%rsp)
               	movl	<rip>, %eax # <addr>
               	andl	$0xffff9fc0, %eax       # imm = 0xFFFF9FC0
               	movl	%ebx, %ecx
               	shll	$0xd, %ecx
               	orl	%ecx, %eax
               	movl	%eax, 0x188(%rsp)
               	leaq	0x188(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x60(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x68(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0x70(%rsp), %rax
               	movq	0x78(%rsp), %rax
               	roundps	$0x4, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0x80(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0x88(%rsp)
               	leaq	0x188(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x188(%rsp), %eax
               	shrq	$0x5, %rax
               	movl	%eax, %r15d
               	andl	$0x1, %r15d
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x188(%rsp)
               	leaq	0x188(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x80(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x88(%rsp), %rax
               	vpermilps	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %r13
               	movsd	0x158(%rsp), %xmm0
               	movss	%xmm0, 0x180(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x180(%rsp)
               	movss	0x180(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	cmpl	%r14d, %r15d
               	setne	%dl
               	movzbq	%dl, %rdx
               	cmpl	%eax, %r13d
               	cmoveq	%rdx, %rcx
               	orq	%rcx, %rbp
               	movups	0x170(%rsp), %xmm14
               	vmovq	%xmm14, %rax
               	movq	%rax, 0x90(%rsp)
               	movups	0x160(%rsp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, 0x98(%rsp)
               	movq	$0x0, 0xa0(%rsp)
               	movq	$0x0, 0xa8(%rsp)
               	movl	<rip>, %eax # <addr>
               	andl	$0xffff9fc0, %eax       # imm = 0xFFFF9FC0
               	movl	%ebx, %ecx
               	shll	$0xd, %ecx
               	orl	%ecx, %eax
               	movl	%eax, 0x188(%rsp)
               	leaq	0x188(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0x90(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x98(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0xa0(%rsp), %rax
               	movq	0xa8(%rsp), %rax
               	roundps	$0xc, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0xb0(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0xb8(%rsp)
               	leaq	0x188(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x188(%rsp), %eax
               	shrq	$0x5, %rax
               	movl	%eax, %r15d
               	andl	$0x1, %r15d
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x188(%rsp)
               	leaq	0x188(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0xb0(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0xb8(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vpermilps	$0x2, %xmm0, %xmm0 # xmm0 = xmm0[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %r13
               	movsd	0x150(%rsp), %xmm0
               	movss	%xmm0, 0x180(%rsp)
               	callq	<addr>
               	movl	%eax, %ecx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x400000, %ecx         # imm = 0x400000
               	xorl	%edx, %edx
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x180(%rsp)
               	movss	0x180(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x1, %ecx
               	testl	%r15d, %r15d
               	setne	%dl
               	movzbq	%dl, %rdx
               	cmpl	%eax, %r13d
               	cmoveq	%rdx, %rcx
               	orq	%rcx, %rbp
               	movups	0x100(%rsp), %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0xc0(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0xc8(%rsp)
               	vmovq	%xmm0, %rax
               	movq	%rax, 0xd0(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0xd8(%rsp)
               	movl	<rip>, %eax # <addr>
               	andl	$0xffff9fc0, %eax       # imm = 0xFFFF9FC0
               	movl	%ebx, %ecx
               	shll	$0xd, %ecx
               	orl	%ecx, %eax
               	movl	%eax, 0x188(%rsp)
               	leaq	0x188(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0xc0(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0xc8(%rsp), %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0xd0(%rsp), %rax
               	movq	0xd8(%rsp), %rax
               	roundpd	$0xc, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0xe0(%rsp)
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, 0xe8(%rsp)
               	leaq	0x188(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x188(%rsp), %eax
               	shrq	$0x5, %rax
               	movl	%eax, %r15d
               	andl	$0x1, %r15d
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x188(%rsp)
               	leaq	0x188(%rsp), %rax
               	ldmxcsr	(%rax)
               	movq	0xe0(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0xe8(%rsp), %rax
               	movapd	%xmm0, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovapd	%xmm1, %xmm0
               	movq	%xmm0, %r13
               	movsd	0x138(%rsp), %xmm0
               	movups	%xmm1, 0xf0(%rsp)
               	movq	%rbx, %rdi
               	callq	<addr>
               	movups	0xf0(%rsp), %xmm1
               	movq	%xmm0, %rax
               	movl	$0x1, %ecx
               	testl	%r15d, %r15d
               	setne	%dl
               	movzbq	%dl, %rdx
               	cmpq	%rax, %r13
               	cmoveq	%rdx, %rcx
               	jmp	<addr>
               	movss	0x180(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%rbx, %rdi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x180(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%rbx, %rdi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x180(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%rbx, %rdi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x180(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%rbx, %rdi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x180(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%rbx, %rdi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x180(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%rbx, %rdi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	orq	%rcx, %rbp
               	vpermilpd	$0x1, %xmm1, %xmm0 # xmm0 = xmm1[1,0]
               	movq	%xmm0, %r15
               	movsd	0x130(%rsp), %xmm0
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%xmm0, %rax
               	cmpq	%rax, %r15
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbp
               	incl	%ebx
               	cmpl	$0x4, %ebx
               	jl	<addr>
               	movl	$0x8, %eax
               	xorl	%ecx, %ecx
               	testq	%rbp, %rbp
               	cmoveq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x170, %rsp            # imm = 0x170
               	retq
               	movss	0x180(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x180(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x180(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x180(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movl	$0x3, %edi
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0x3e, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x3, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0x18, %rcx, %rcx
               	subq	%rcx, %rax
               	vmovq	(%rdx,%rax,8), %xmm14
               	movsd	%xmm14, 0x130(%rsp)
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	movl	$0x1, %edx
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	andq	$0xf, %rcx
               	shlxq	%rcx, %rdx, %rcx
               	movslq	%ecx, %rcx
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rcx, %xmm2
               	vdivsd	%xmm2, %xmm1, %xmm14
               	movsd	%xmm14, 0x130(%rsp)
               	testb	$0x1, %al
               	je	<addr>
               	movsd	0x130(%rsp), %xmm14
               	vxorpd	<rip>, %xmm14, %xmm14 # <addr>
               	movsd	%xmm14, 0x130(%rsp)
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0x3e, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x3, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0x18, %rcx, %rcx
               	subq	%rcx, %rax
               	vmovq	(%rdx,%rax,8), %xmm14
               	movsd	%xmm14, 0x138(%rsp)
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rcx, %xmm0
               	movl	$0x1, %edx
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	andq	$0xf, %rcx
               	shlxq	%rcx, %rdx, %rcx
               	movslq	%ecx, %rcx
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	vdivsd	%xmm1, %xmm0, %xmm14
               	movsd	%xmm14, 0x138(%rsp)
               	testb	$0x1, %al
               	je	<addr>
               	movsd	0x138(%rsp), %xmm14
               	vxorpd	<rip>, %xmm14, %xmm14 # <addr>
               	movsd	%xmm14, 0x138(%rsp)
               	jmp	<addr>

<check_dot_products>:
               	subq	$0x158, %rsp            # imm = 0x158
               	pushq	%rbp
               	pushq	%rbx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3d, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	shrq	$0x28, %rax
               	andq	$0x7, %rax
               	movss	(%rcx,%rax,4), %xmm0
               	movss	%xmm0, 0x60(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3d, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	shrq	$0x28, %rax
               	andq	$0x7, %rax
               	movss	(%rcx,%rax,4), %xmm0
               	movss	%xmm0, 0x70(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3d, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	shrq	$0x28, %rax
               	andq	$0x7, %rax
               	movss	(%rcx,%rax,4), %xmm0
               	movss	%xmm0, 0x64(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3d, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	shrq	$0x28, %rax
               	andq	$0x7, %rax
               	movss	(%rcx,%rax,4), %xmm0
               	movss	%xmm0, 0x74(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3d, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	shrq	$0x28, %rax
               	andq	$0x7, %rax
               	movss	(%rcx,%rax,4), %xmm0
               	movss	%xmm0, 0x68(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3d, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	shrq	$0x28, %rax
               	andq	$0x7, %rax
               	movss	(%rcx,%rax,4), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3d, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	shrq	$0x28, %rax
               	andq	$0x7, %rax
               	movss	(%rcx,%rax,4), %xmm0
               	movss	%xmm0, 0x6c(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3d, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	shrq	$0x28, %rax
               	andq	$0x7, %rax
               	movss	(%rcx,%rax,4), %xmm0
               	movss	%xmm0, 0x7c(%rsp)
               	movups	0x60(%rsp), %xmm14
               	movups	%xmm14, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm14
               	movups	%xmm14, 0x40(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movss	%xmm0, (%rdx)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	leaq	0xe0(%rsp), %rcx
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	addq	%rcx, %rdx
               	movl	$0xff, %ecx
               	leaq	0x4(%rax), %rsi
               	sarxq	%rsi, %rcx, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	leaq	0x60(%rsp), %rcx
               	movss	0x60(%rsp,%rax,4), %xmm0
               	leaq	0x70(%rsp), %rcx
               	vmulss	0x70(%rsp,%rax,4), %xmm0, %xmm0
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0xe0(%rsp), %xmm0
               	movss	0xe4(%rsp), %xmm1
               	addss	%xmm1, %xmm0
               	movss	0xe8(%rsp), %xmm1
               	movss	0xec(%rsp), %xmm2
               	addss	%xmm2, %xmm1
               	vaddss	%xmm1, %xmm0, %xmm14
               	movsd	%xmm14, 0x38(%rsp)
               	movups	0x50(%rsp), %xmm14
               	movups	0x40(%rsp), %xmm15
               	vdpps	$0xff, %xmm15, %xmm14, %xmm1
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x28(%rsp)
               	callq	<addr>
               	movq	%rax, %rbx
               	movsd	0x38(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	xorl	%edx, %edx
               	cmpl	%eax, %ebx
               	movq	%rdx, %rbx
               	cmovneq	%rcx, %rbx
               	movups	0x28(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x38(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x28(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x38(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x28(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x38(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	xorl	%eax, %eax
               	jmp	<addr>
               	movss	%xmm0, (%rdx)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	leaq	0xf0(%rsp), %rcx
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	addq	%rcx, %rdx
               	movl	$0xf1, %ecx
               	leaq	0x4(%rax), %rsi
               	sarxq	%rsi, %rcx, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	leaq	0x60(%rsp), %rcx
               	movss	0x60(%rsp,%rax,4), %xmm0
               	leaq	0x70(%rsp), %rcx
               	vmulss	0x70(%rsp,%rax,4), %xmm0, %xmm0
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0xf0(%rsp), %xmm0
               	movss	0xf4(%rsp), %xmm1
               	addss	%xmm1, %xmm0
               	movss	0xf8(%rsp), %xmm1
               	movss	0xfc(%rsp), %xmm2
               	addss	%xmm2, %xmm1
               	vaddss	%xmm1, %xmm0, %xmm14
               	movsd	%xmm14, 0x28(%rsp)
               	xorps	%xmm14, %xmm14
               	movsd	%xmm14, 0x20(%rsp)
               	xorps	%xmm14, %xmm14
               	movsd	%xmm14, 0x18(%rsp)
               	xorps	%xmm14, %xmm14
               	movsd	%xmm14, 0x10(%rsp)
               	movups	0x50(%rsp), %xmm14
               	movups	0x40(%rsp), %xmm15
               	vdpps	$0xf1, %xmm15, %xmm14, %xmm1
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x30(%rsp)
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x28(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x30(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x20(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x30(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x18(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x30(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x10(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	xorl	%eax, %eax
               	jmp	<addr>
               	movss	%xmm0, (%rdx)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	leaq	0x100(%rsp), %rcx
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	addq	%rcx, %rdx
               	movl	$0x7f, %ecx
               	leaq	0x4(%rax), %rsi
               	sarxq	%rsi, %rcx, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	leaq	0x60(%rsp), %rcx
               	movss	0x60(%rsp,%rax,4), %xmm0
               	leaq	0x70(%rsp), %rcx
               	vmulss	0x70(%rsp,%rax,4), %xmm0, %xmm0
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x100(%rsp), %xmm0
               	movss	0x104(%rsp), %xmm1
               	addss	%xmm1, %xmm0
               	movss	0x108(%rsp), %xmm1
               	movss	0x10c(%rsp), %xmm2
               	addss	%xmm2, %xmm1
               	vaddss	%xmm1, %xmm0, %xmm14
               	movsd	%xmm14, 0x38(%rsp)
               	movups	0x50(%rsp), %xmm14
               	movups	0x40(%rsp), %xmm15
               	vdpps	$0x7f, %xmm15, %xmm14, %xmm1
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x28(%rsp)
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x38(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x28(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x38(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x28(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x38(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x28(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x38(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	xorl	%eax, %eax
               	jmp	<addr>
               	movss	%xmm0, (%rdx)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	leaq	0x110(%rsp), %rcx
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	addq	%rcx, %rdx
               	movl	$0x3c, %ecx
               	leaq	0x4(%rax), %rsi
               	sarxq	%rsi, %rcx, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	leaq	0x60(%rsp), %rcx
               	movss	0x60(%rsp,%rax,4), %xmm0
               	leaq	0x70(%rsp), %rcx
               	vmulss	0x70(%rsp,%rax,4), %xmm0, %xmm0
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x110(%rsp), %xmm0
               	movss	0x114(%rsp), %xmm1
               	addss	%xmm1, %xmm0
               	movss	0x118(%rsp), %xmm1
               	movss	0x11c(%rsp), %xmm2
               	addss	%xmm2, %xmm1
               	vaddss	%xmm1, %xmm0, %xmm14
               	movsd	%xmm14, 0x28(%rsp)
               	xorps	%xmm14, %xmm14
               	movsd	%xmm14, 0x20(%rsp)
               	xorps	%xmm14, %xmm14
               	movsd	%xmm14, 0x18(%rsp)
               	movups	0x50(%rsp), %xmm14
               	movups	0x40(%rsp), %xmm15
               	vdpps	$0x3c, %xmm15, %xmm14, %xmm1
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x30(%rsp)
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x20(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x30(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x18(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x30(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x28(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x30(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x28(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	xorl	%eax, %eax
               	jmp	<addr>
               	movss	%xmm0, (%rdx)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	leaq	0x120(%rsp), %rcx
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	addq	%rcx, %rdx
               	movl	$0xa5, %ecx
               	leaq	0x4(%rax), %rsi
               	sarxq	%rsi, %rcx, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	leaq	0x60(%rsp), %rcx
               	movss	0x60(%rsp,%rax,4), %xmm0
               	leaq	0x70(%rsp), %rcx
               	vmulss	0x70(%rsp,%rax,4), %xmm0, %xmm0
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x120(%rsp), %xmm0
               	movss	0x124(%rsp), %xmm1
               	addss	%xmm1, %xmm0
               	movss	0x128(%rsp), %xmm1
               	movss	0x12c(%rsp), %xmm2
               	addss	%xmm2, %xmm1
               	vaddss	%xmm1, %xmm0, %xmm14
               	movsd	%xmm14, 0x28(%rsp)
               	xorps	%xmm14, %xmm14
               	movsd	%xmm14, 0x20(%rsp)
               	xorps	%xmm14, %xmm14
               	movsd	%xmm14, 0x18(%rsp)
               	movups	0x50(%rsp), %xmm14
               	movups	0x40(%rsp), %xmm15
               	vdpps	$0xa5, %xmm15, %xmm14, %xmm1
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x30(%rsp)
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x28(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x30(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x20(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x30(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x28(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x30(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x18(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	xorl	%eax, %eax
               	jmp	<addr>
               	movss	%xmm0, (%rdx)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	leaq	%cs:0x130(%rsp), %rcx
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	addq	%rcx, %rdx
               	movl	$0xf, %ecx
               	leaq	0x4(%rax), %rsi
               	sarxq	%rsi, %rcx, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	leaq	0x60(%rsp), %rcx
               	movss	0x60(%rsp,%rax,4), %xmm0
               	leaq	0x70(%rsp), %rcx
               	vmulss	0x70(%rsp,%rax,4), %xmm0, %xmm0
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x130(%rsp), %xmm0
               	movss	0x134(%rsp), %xmm1
               	addss	%xmm1, %xmm0
               	movss	0x138(%rsp), %xmm1
               	movss	0x13c(%rsp), %xmm2
               	addss	%xmm2, %xmm1
               	vaddss	%xmm1, %xmm0, %xmm14
               	movsd	%xmm14, 0x38(%rsp)
               	movups	0x50(%rsp), %xmm14
               	movups	0x40(%rsp), %xmm15
               	vdpps	$0xf, %xmm15, %xmm14, %xmm1
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x28(%rsp)
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x38(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x28(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x38(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x28(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x38(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x28(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x38(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	xorl	%eax, %eax
               	jmp	<addr>
               	movss	%xmm0, (%rdx)
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x4, %eax
               	jge	<addr>
               	leaq	0x140(%rsp), %rcx
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	addq	%rcx, %rdx
               	movl	$0xf0, %ecx
               	leaq	0x4(%rax), %rsi
               	sarxq	%rsi, %rcx, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	leaq	0x60(%rsp), %rcx
               	movss	0x60(%rsp,%rax,4), %xmm0
               	leaq	0x70(%rsp), %rcx
               	vmulss	0x70(%rsp,%rax,4), %xmm0, %xmm0
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x140(%rsp), %xmm0
               	movss	0x144(%rsp), %xmm0
               	movss	0x148(%rsp), %xmm0
               	movss	0x14c(%rsp), %xmm0
               	xorps	%xmm14, %xmm14
               	movsd	%xmm14, 0x28(%rsp)
               	xorps	%xmm14, %xmm14
               	movsd	%xmm14, 0x20(%rsp)
               	xorps	%xmm14, %xmm14
               	movsd	%xmm14, 0x18(%rsp)
               	xorps	%xmm14, %xmm14
               	movsd	%xmm14, 0x10(%rsp)
               	movups	0x50(%rsp), %xmm14
               	movups	0x40(%rsp), %xmm15
               	vdpps	$0xf0, %xmm15, %xmm14, %xmm1
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x30(%rsp)
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x28(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x30(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x20(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x30(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x18(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x30(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x10(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	xorl	%eax, %eax
               	jmp	<addr>
               	movss	%xmm0, (%rdx)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	leaq	%cs:0x150(%rsp), %rcx
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	addq	%rcx, %rdx
               	movl	$0x82, %ecx
               	leaq	0x4(%rax), %rsi
               	sarxq	%rsi, %rcx, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	leaq	0x60(%rsp), %rcx
               	movss	0x60(%rsp,%rax,4), %xmm0
               	leaq	0x70(%rsp), %rcx
               	vmulss	0x70(%rsp,%rax,4), %xmm0, %xmm0
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	jmp	<addr>
               	movss	0x150(%rsp), %xmm0
               	movss	0x154(%rsp), %xmm1
               	addss	%xmm1, %xmm0
               	movss	0x158(%rsp), %xmm1
               	movss	0x15c(%rsp), %xmm2
               	addss	%xmm2, %xmm1
               	vaddss	%xmm1, %xmm0, %xmm14
               	movsd	%xmm14, 0x38(%rsp)
               	xorps	%xmm14, %xmm14
               	movsd	%xmm14, 0x30(%rsp)
               	xorps	%xmm14, %xmm14
               	movsd	%xmm14, 0x28(%rsp)
               	xorps	%xmm14, %xmm14
               	movsd	%xmm14, 0x20(%rsp)
               	movups	0x50(%rsp), %xmm14
               	movups	0x40(%rsp), %xmm15
               	vdpps	$0x82, %xmm15, %xmm14, %xmm1
               	vmovaps	%xmm1, %xmm0
               	movups	%xmm1, 0x50(%rsp)
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x30(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x50(%rsp), %xmm14
               	vpermilps	$0x1, %xmm14, %xmm0 # xmm0 = xmm14[1,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x38(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x50(%rsp), %xmm14
               	vpermilps	$0x2, %xmm14, %xmm0 # xmm0 = xmm14[2,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x28(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	cmovneq	%rcx, %rbx
               	movups	0x50(%rsp), %xmm14
               	vpermilps	$0x3, %xmm14, %xmm0 # xmm0 = xmm14[3,0,0,0]
               	callq	<addr>
               	movq	%rax, %rbp
               	movsd	0x20(%rsp), %xmm0
               	callq	<addr>
               	movl	$0x10, %ecx
               	cmpl	%eax, %ebp
               	movq	%rbx, %rax
               	cmovneq	%rcx, %rax
               	movss	0x60(%rsp), %xmm0
               	vcvtss2sd	%xmm0, %xmm0, %xmm2
               	vmovq	%xmm2, %xmm0            # xmm0 = xmm2[0],zero
               	movss	0x64(%rsp), %xmm1
               	cvtss2sd	%xmm1, %xmm1
               	vmulsd	<rip>, %xmm1, %xmm3 # <addr>
               	vunpcklpd	%xmm3, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm3[0]
               	movss	0x78(%rsp), %xmm1
               	vcvtss2sd	%xmm1, %xmm1, %xmm4
               	vmovq	%xmm4, %xmm1            # xmm1 = xmm4[0],zero
               	movss	0x7c(%rsp), %xmm5
               	cvtss2sd	%xmm5, %xmm5
               	vunpcklpd	%xmm5, %xmm1, %xmm1 # xmm1 = xmm1[0],xmm5[0]
               	movapd	%xmm2, %xmm6
               	movapd	%xmm4, %xmm7
               	mulsd	%xmm7, %xmm6
               	movsd	%xmm6, 0x80(%rsp)
               	movapd	%xmm3, %xmm6
               	movapd	%xmm5, %xmm7
               	mulsd	%xmm7, %xmm6
               	movsd	%xmm6, 0x88(%rsp)
               	movsd	0x80(%rsp), %xmm6
               	movsd	0x88(%rsp), %xmm7
               	vaddsd	%xmm7, %xmm6, %xmm7
               	vdppd	$0x33, %xmm1, %xmm0, %xmm6
               	vmovapd	%xmm6, %xmm8
               	movq	%xmm8, %rdx
               	movq	%xmm7, %rcx
               	cmpq	%rcx, %rdx
               	jne	<addr>
               	vpermilpd	$0x1, %xmm6, %xmm6 # xmm6 = xmm6[1,0]
               	movq	%xmm6, %rdx
               	cmpq	%rcx, %rdx
               	je	<addr>
               	movl	$0x10, %eax
               	movapd	%xmm2, %xmm6
               	movapd	%xmm4, %xmm7
               	mulsd	%xmm7, %xmm6
               	movsd	%xmm6, 0x90(%rsp)
               	movapd	%xmm3, %xmm6
               	movapd	%xmm5, %xmm7
               	mulsd	%xmm7, %xmm6
               	movsd	%xmm6, 0x98(%rsp)
               	movsd	0x90(%rsp), %xmm6
               	movsd	0x98(%rsp), %xmm7
               	vaddsd	%xmm7, %xmm6, %xmm7
               	vdppd	$0x31, %xmm1, %xmm0, %xmm6
               	vmovapd	%xmm6, %xmm8
               	movq	%xmm8, %rcx
               	movq	%xmm7, %rdx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	vpermilpd	$0x1, %xmm6, %xmm6 # xmm6 = xmm6[1,0]
               	movq	%xmm6, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x10, %eax
               	movapd	%xmm2, %xmm6
               	movapd	%xmm4, %xmm7
               	mulsd	%xmm7, %xmm6
               	movsd	%xmm6, 0xa0(%rsp)
               	movq	$0x0, 0xa8(%rsp)
               	movsd	0xa0(%rsp), %xmm6
               	movsd	0xa8(%rsp), %xmm7
               	vaddsd	%xmm7, %xmm6, %xmm8
               	vdppd	$0x12, %xmm1, %xmm0, %xmm6
               	vmovapd	%xmm6, %xmm7
               	movq	%xmm7, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	vpermilpd	$0x1, %xmm6, %xmm6 # xmm6 = xmm6[1,0]
               	movq	%xmm6, %rcx
               	movq	%xmm8, %rdx
               	cmpq	%rdx, %rcx
               	je	<addr>
               	movl	$0x10, %eax
               	movq	$0x0, 0xb0(%rsp)
               	movapd	%xmm3, %xmm6
               	movapd	%xmm5, %xmm7
               	mulsd	%xmm7, %xmm6
               	movsd	%xmm6, 0xb8(%rsp)
               	movsd	0xb0(%rsp), %xmm6
               	movsd	0xb8(%rsp), %xmm7
               	vaddsd	%xmm7, %xmm6, %xmm7
               	vdppd	$0x23, %xmm1, %xmm0, %xmm6
               	vmovapd	%xmm6, %xmm8
               	movq	%xmm8, %rdx
               	movq	%xmm7, %rcx
               	cmpq	%rcx, %rdx
               	jne	<addr>
               	vpermilpd	$0x1, %xmm6, %xmm6 # xmm6 = xmm6[1,0]
               	movq	%xmm6, %rdx
               	cmpq	%rcx, %rdx
               	je	<addr>
               	movl	$0x10, %eax
               	movq	$0x0, 0xc0(%rsp)
               	movq	$0x0, 0xc8(%rsp)
               	movsd	0xc0(%rsp), %xmm6
               	movsd	0xc8(%rsp), %xmm7
               	vaddsd	%xmm7, %xmm6, %xmm7
               	vdppd	$0x3, %xmm1, %xmm0, %xmm6
               	vmovapd	%xmm6, %xmm8
               	movq	%xmm8, %rdx
               	movq	%xmm7, %rcx
               	cmpq	%rcx, %rdx
               	jne	<addr>
               	vpermilpd	$0x1, %xmm6, %xmm6 # xmm6 = xmm6[1,0]
               	movq	%xmm6, %rdx
               	cmpq	%rcx, %rdx
               	je	<addr>
               	movl	$0x10, %eax
               	mulsd	%xmm4, %xmm2
               	movsd	%xmm2, 0xd0(%rsp)
               	movapd	%xmm3, %xmm2
               	movapd	%xmm5, %xmm3
               	mulsd	%xmm3, %xmm2
               	movsd	%xmm2, 0xd8(%rsp)
               	movsd	0xd0(%rsp), %xmm2
               	movsd	0xd8(%rsp), %xmm2
               	vdppd	$0xf0, %xmm1, %xmm0, %xmm0
               	vmovapd	%xmm0, %xmm1
               	movq	%xmm1, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	movq	%xmm0, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x10, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	shrq	$0x2c, %rax
               	subq	$0x80000, %rax          # imm = 0x80000
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	vdivss	<rip>, %xmm0, %xmm0 # <addr>
               	jmp	<addr>
               	shrq	$0x2c, %rax
               	subq	$0x80000, %rax          # imm = 0x80000
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	vdivss	<rip>, %xmm0, %xmm0 # <addr>
               	jmp	<addr>
               	shrq	$0x2c, %rax
               	subq	$0x80000, %rax          # imm = 0x80000
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	vdivss	<rip>, %xmm0, %xmm0 # <addr>
               	jmp	<addr>
               	shrq	$0x2c, %rax
               	subq	$0x80000, %rax          # imm = 0x80000
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	vdivss	<rip>, %xmm0, %xmm0 # <addr>
               	jmp	<addr>
               	shrq	$0x2c, %rax
               	subq	$0x80000, %rax          # imm = 0x80000
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	vdivss	<rip>, %xmm0, %xmm0 # <addr>
               	jmp	<addr>
               	shrq	$0x2c, %rax
               	subq	$0x80000, %rax          # imm = 0x80000
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	vdivss	<rip>, %xmm0, %xmm0 # <addr>
               	jmp	<addr>
               	shrq	$0x2c, %rax
               	subq	$0x80000, %rax          # imm = 0x80000
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	vdivss	<rip>, %xmm0, %xmm0 # <addr>
               	jmp	<addr>
               	shrq	$0x2c, %rax
               	subq	$0x80000, %rax          # imm = 0x80000
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	vdivss	<rip>, %xmm0, %xmm0 # <addr>
               	jmp	<addr>

<check_insert_extract>:
               	subq	$0x48, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	imull	$0x4f6cdd1d, %eax, %ecx # imm = 0x4F6CDD1D
               	vmovd	%ecx, %xmm0
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x2545f4914f6cdd1d, %rbx # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %rbx
               	shrq	$0x7, %rbx
               	vmovd	%ebx, %xmm1
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	imull	$0x4f6cdd1d, %eax, %ecx # imm = 0x4F6CDD1D
               	vpinsrd	$0x1, %ecx, %xmm0, %xmm0
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x2545f4914f6cdd1d, %rcx # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %rcx
               	shrq	$0x7, %rcx
               	vpinsrd	$0x1, %ecx, %xmm1, %xmm1
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	imull	$0x4f6cdd1d, %eax, %ecx # imm = 0x4F6CDD1D
               	vpinsrd	$0x2, %ecx, %xmm0, %xmm0
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x2545f4914f6cdd1d, %rbp # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %rbp
               	shrq	$0x7, %rbp
               	vpinsrd	$0x2, %ebp, %xmm1, %xmm1
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	imull	$0x4f6cdd1d, %eax, %ecx # imm = 0x4F6CDD1D
               	vpinsrd	$0x3, %ecx, %xmm0, %xmm0
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r14 # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %r14
               	shrq	$0x7, %r14
               	vpinsrd	$0x3, %r14d, %xmm1, %xmm1
               	movups	%xmm0, 0x40(%rsp)
               	movl	%ebx, 0x40(%rsp)
               	vinsertps	$0x0, %xmm1, %xmm0, %xmm2 # xmm2 = xmm1[0],xmm0[1,2,3]
               	movups	%xmm2, 0x50(%rsp)
               	movups	%xmm1, 0x30(%rsp)
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x40(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movups	0x20(%rsp), %xmm0
               	movl	$0x20, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	movq	%rdx, %r15
               	cmovneq	%rcx, %r15
               	movups	%xmm0, 0x40(%rsp)
               	movl	%ebx, 0x44(%rsp)
               	movups	0x30(%rsp), %xmm15
               	vinsertps	$0x10, %xmm15, %xmm0, %xmm1 # xmm1 = xmm0[0],xmm15[0],xmm0[2,3]
               	movups	%xmm1, 0x50(%rsp)
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x40(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movups	0x20(%rsp), %xmm0
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r15
               	movups	%xmm0, 0x40(%rsp)
               	movq	$0x0, 0x48(%rsp)
               	movups	0x30(%rsp), %xmm15
               	vinsertps	$0x6c, %xmm15, %xmm0, %xmm1 # xmm1 = xmm0[0,1],zero,zero
               	movups	%xmm1, 0x50(%rsp)
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x40(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movups	0x20(%rsp), %xmm0
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r15
               	movups	%xmm0, 0x40(%rsp)
               	movl	%ebp, 0x4c(%rsp)
               	movl	$0x0, 0x40(%rsp)
               	movups	0x30(%rsp), %xmm15
               	vinsertps	$0xb1, %xmm15, %xmm0, %xmm1 # xmm1 = zero,xmm0[1,2],xmm15[2]
               	movups	%xmm1, 0x50(%rsp)
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x40(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movups	0x20(%rsp), %xmm0
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r15
               	movups	%xmm0, 0x40(%rsp)
               	movl	%r14d, 0x4c(%rsp)
               	movups	0x30(%rsp), %xmm15
               	vinsertps	$0xf0, %xmm15, %xmm0, %xmm1 # xmm1 = xmm0[0,1,2],xmm15[3]
               	movups	%xmm1, 0x50(%rsp)
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x40(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movups	0x20(%rsp), %xmm0
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r15
               	movups	%xmm0, 0x40(%rsp)
               	movq	$0x0, 0x40(%rsp)
               	movq	$0x0, 0x48(%rsp)
               	movups	0x30(%rsp), %xmm15
               	vinsertps	$0xcf, %xmm15, %xmm0, %xmm1 # xmm1 = zero,zero,zero,zero
               	movups	%xmm1, 0x50(%rsp)
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x40(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movups	0x20(%rsp), %xmm0
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r15
               	movups	%xmm0, 0x40(%rsp)
               	movl	$0x0, 0x44(%rsp)
               	movl	$0x0, 0x4c(%rsp)
               	movups	0x30(%rsp), %xmm15
               	vinsertps	$0x3a, %xmm15, %xmm0, %xmm1 # xmm1 = xmm0[0],zero,xmm0[2],zero
               	movups	%xmm1, 0x50(%rsp)
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x40(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movups	0x20(%rsp), %xmm0
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r15
               	movups	%xmm0, 0x40(%rsp)
               	movl	$0x0, 0x44(%rsp)
               	movl	$0x0, 0x48(%rsp)
               	movups	0x30(%rsp), %xmm15
               	vinsertps	$0x96, %xmm15, %xmm0, %xmm0 # xmm0 = xmm0[0],zero,zero,xmm0[3]
               	movups	%xmm0, 0x50(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x40(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	movq	%r15, %rax
               	cmovneq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq

<check_blends>:
               	subq	$0x90, %rsp
               	pushq	%rbx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movl	%eax, 0x40(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	shrq	$0x3, %rax
               	movl	%eax, 0x50(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	shrq	$0x11, %rax
               	movl	%eax, 0x60(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movl	%eax, 0x44(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	shrq	$0x3, %rax
               	movl	%eax, 0x54(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	shrq	$0x11, %rax
               	movl	%eax, 0x64(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movl	%eax, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	shrq	$0x3, %rax
               	movl	%eax, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	shrq	$0x11, %rax
               	movl	%eax, 0x68(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movl	%eax, 0x4c(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	shrq	$0x3, %rax
               	movl	%eax, 0x5c(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	shrq	$0x11, %rax
               	movl	%eax, 0x6c(%rsp)
               	movups	0x40(%rsp), %xmm0
               	movups	0x50(%rsp), %xmm1
               	movups	0x60(%rsp), %xmm14
               	movups	%xmm14, 0x20(%rsp)
               	vmovd	%xmm0, %eax
               	movl	%eax, 0x70(%rsp)
               	vpextrd	$0x1, %xmm0, %eax
               	movl	%eax, 0x74(%rsp)
               	vpextrd	$0x2, %xmm0, %eax
               	movl	%eax, 0x78(%rsp)
               	vpextrd	$0x3, %xmm0, %eax
               	movl	%eax, 0x7c(%rsp)
               	vblendps	$0x0, %xmm1, %xmm0, %xmm2 # xmm2 = xmm0[0,1,2,3]
               	movups	%xmm2, 0x80(%rsp)
               	movups	%xmm1, 0x30(%rsp)
               	movups	%xmm0, 0x10(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x70(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movups	0x10(%rsp), %xmm0
               	movl	$0x40, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	movq	%rdx, %rbx
               	cmovneq	%rcx, %rbx
               	movl	0x50(%rsp), %eax
               	movl	%eax, 0x70(%rsp)
               	movl	0x44(%rsp), %eax
               	movl	%eax, 0x74(%rsp)
               	movl	0x58(%rsp), %eax
               	movl	%eax, 0x78(%rsp)
               	movl	0x4c(%rsp), %eax
               	movl	%eax, 0x7c(%rsp)
               	movups	0x30(%rsp), %xmm15
               	vblendps	$0x5, %xmm15, %xmm0, %xmm1 # xmm1 = xmm15[0],xmm0[1],xmm15[2],xmm0[3]
               	movups	%xmm1, 0x80(%rsp)
               	movups	%xmm0, 0x10(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x70(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movups	0x10(%rsp), %xmm0
               	movl	$0x40, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbx
               	movl	0x40(%rsp), %eax
               	movl	%eax, 0x70(%rsp)
               	movl	0x54(%rsp), %eax
               	movl	%eax, 0x74(%rsp)
               	movl	0x48(%rsp), %eax
               	movl	%eax, 0x78(%rsp)
               	movl	0x5c(%rsp), %eax
               	movl	%eax, 0x7c(%rsp)
               	movups	0x30(%rsp), %xmm15
               	vblendps	$0xa, %xmm15, %xmm0, %xmm1 # xmm1 = xmm0[0],xmm15[1],xmm0[2],xmm15[3]
               	movups	%xmm1, 0x80(%rsp)
               	movups	%xmm0, 0x10(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x70(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movups	0x10(%rsp), %xmm0
               	movl	$0x40, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbx
               	movl	0x50(%rsp), %eax
               	movl	%eax, 0x70(%rsp)
               	movl	0x54(%rsp), %eax
               	movl	%eax, 0x74(%rsp)
               	movl	0x58(%rsp), %eax
               	movl	%eax, 0x78(%rsp)
               	movl	0x5c(%rsp), %eax
               	movl	%eax, 0x7c(%rsp)
               	movups	0x30(%rsp), %xmm15
               	vblendps	$0xf, %xmm15, %xmm0, %xmm1 # xmm1 = xmm15[0,1,2,3]
               	movups	%xmm1, 0x80(%rsp)
               	movups	%xmm0, 0x10(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x70(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movups	0x10(%rsp), %xmm0
               	movl	$0x40, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbx
               	movl	0x50(%rsp), %eax
               	movl	%eax, 0x70(%rsp)
               	movl	0x44(%rsp), %eax
               	movl	%eax, 0x74(%rsp)
               	movl	0x48(%rsp), %eax
               	movl	%eax, 0x78(%rsp)
               	movl	0x5c(%rsp), %eax
               	movl	%eax, 0x7c(%rsp)
               	movups	0x30(%rsp), %xmm15
               	vblendps	$0x9, %xmm15, %xmm0, %xmm1 # xmm1 = xmm15[0],xmm0[1,2],xmm15[3]
               	movups	%xmm1, 0x80(%rsp)
               	movups	%xmm0, 0x10(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x70(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movups	0x10(%rsp), %xmm0
               	movl	$0x40, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbx
               	movl	0x60(%rsp), %eax
               	shrq	$0x1f, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	0x50(%rsp), %eax
               	movl	%eax, 0x70(%rsp)
               	movl	0x64(%rsp), %eax
               	shrq	$0x1f, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	0x54(%rsp), %eax
               	movl	%eax, 0x74(%rsp)
               	movl	0x68(%rsp), %eax
               	shrq	$0x1f, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	0x58(%rsp), %eax
               	movl	%eax, 0x78(%rsp)
               	movl	0x6c(%rsp), %eax
               	shrq	$0x1f, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	0x5c(%rsp), %eax
               	movl	%eax, 0x7c(%rsp)
               	vmovups	0x20(%rsp), %xmm15
               	vblendvps	%xmm15, 0x30(%rsp), %xmm0, %xmm1
               	movups	%xmm1, 0x80(%rsp)
               	movups	%xmm0, 0x10(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x70(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movups	0x10(%rsp), %xmm0
               	movl	$0x40, %ecx
               	testq	%rax, %rax
               	cmoveq	%rbx, %rcx
               	movups	0x30(%rsp), %xmm15
               	vblendpd	$0x2, %xmm15, %xmm0, %xmm1 # xmm1 = xmm0[0],xmm15[1]
               	movups	%xmm1, 0x80(%rsp)
               	vmovd	%xmm1, %eax
               	cmpl	0x40(%rsp), %eax
               	jne	<addr>
               	vpextrd	$0x1, %xmm1, %eax
               	cmpl	0x44(%rsp), %eax
               	jne	<addr>
               	vpextrd	$0x2, %xmm1, %eax
               	cmpl	0x58(%rsp), %eax
               	jne	<addr>
               	vpextrd	$0x3, %xmm1, %eax
               	cmpl	0x5c(%rsp), %eax
               	je	<addr>
               	movl	$0x40, %ecx
               	vmovups	0x20(%rsp), %xmm15
               	vblendvpd	%xmm15, 0x30(%rsp), %xmm0, %xmm0
               	movups	%xmm0, 0x80(%rsp)
               	xorl	%eax, %eax
               	movl	0x80(%rsp,%rax,4), %edi
               	movq	%rax, %r8
               	orq	$0x1, %r8
               	movl	0x60(%rsp,%r8,4), %edx
               	shrq	$0x1f, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	0x50(%rsp,%rax,4), %edx
               	movl	$0x40, %r8d
               	cmpl	%edx, %edi
               	cmovneq	%r8, %rcx
               	jmp	<addr>
               	movl	%cs:0x40(%rsp,%rax,4), %edx
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
               	movl	0x4c(%rsp), %eax
               	jmp	<addr>
               	movl	0x48(%rsp), %eax
               	jmp	<addr>
               	movl	0x44(%rsp), %eax
               	jmp	<addr>
               	movl	0x40(%rsp), %eax
               	jmp	<addr>

<main>:
               	subq	$0x18, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	leaq	0x18(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	%cs:0x18(%rsp), %eax
               	movl	%eax, <rip> # <addr>
               	xorl	%ebp, %ebp
               	movq	%rbp, %rbx
               	callq	<addr>
               	orl	%eax, %ebx
               	callq	<addr>
               	orl	%eax, %ebx
               	callq	<addr>
               	orl	%eax, %ebx
               	callq	<addr>
               	orl	%eax, %ebx
               	callq	<addr>
               	orl	%eax, %ebx
               	callq	<addr>
               	orl	%eax, %ebx
               	callq	<addr>
               	orl	%eax, %ebx
               	incl	%ebp
               	cmpl	$0x12c, %ebp            # imm = 0x12C
               	jl	<addr>
               	movq	%rbx, %rax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x18, %rsp
               	retq
