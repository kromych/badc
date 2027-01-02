
if_converted_arms.x64:	file format elf64-x86-64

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

<makeq>:
               	movl	%edi, %ecx
               	negl	%ecx
               	movl	%edi, %eax
               	shlq	$0x20, %rcx
               	orq	%rcx, %rax
               	retq

<narrow_compare_in_arm>:
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movl	$0x7, %edi
               	callq	<addr>
               	movq	%rax, %rdx
               	shrq	$0x20, %rdx
               	xorl	%ecx, %ecx
               	cmpl	$0x7, %eax
               	sete	%al
               	movzbq	%al, %rax
               	cmpq	$0x12, %rbx
               	cmovneq	%rcx, %rax
               	cmpl	$-0x7, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testq	%rax, %rax
               	cmovneq	%rdx, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	retq

<late_operands>:
               	pushq	%rbx
               	movq	0x10(%rsp), %rax
               	movswq	0x28(%rsp), %r10
               	movslq	0x30(%rsp), %r11
               	leaq	(%r10,%r10,2), %r10
               	decq	%r11
               	cmpb	$0x0, 0x20(%rsp)
               	cmovleq	%r11, %r10
               	leal	(%r10,%r10,4), %r10d
               	movslq	%r10d, %r10
               	addq	%r10, %rax
               	movsbq	0x20(%rsp), %r10
               	addq	%r10, %rax
               	addq	%rdi, %rax
               	addq	%rsi, %rax
               	addq	%rdx, %rax
               	addq	%rcx, %rax
               	addq	%r8, %rax
               	addq	%r9, %rax
               	addq	0x18(%rsp), %rax
               	popq	%rbx
               	retq

<swap_if>:
               	testb	$0x1, %dl
               	movq	%rdi, %rax
               	cmovneq	%rsi, %rax
               	cmovneq	%rdi, %rsi
               	imulq	$0xa, %rax, %rax
               	addq	%rsi, %rax
               	retq

<diamond>:
               	movq	%rsi, %rax
               	subq	%rdi, %rax
               	movq	%rdi, %rcx
               	subq	%rsi, %rcx
               	cmpq	%rsi, %rdi
               	cmovgeq	%rcx, %rax
               	retq

<count_below>:
               	movslq	%esi, %rsi
               	xorl	%eax, %eax
               	cmpl	$0x10, %esi
               	jl	<addr>
               	movq	%rsi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vmovd	%edx, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rdi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vpcmpgtd	%ymm2, %ymm1, %ymm2
               	vpsubd	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	vzeroupper
               	cmpl	%esi, %eax
               	jge	<addr>
               	leaq	%cs:0x1(%rcx), %r8
               	cmpl	%edx, (%rdi,%rax,4)
               	cmovlq	%r8, %rcx
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq
               	movq	%rax, %rcx
               	jmp	<addr>

<inc_unless>:
               	leaq	0x1(%rdi), %rax
               	testl	%esi, %esi
               	cmovneq	%rdi, %rax
               	retq

<scale>:
               	testl	%edi, %edi
               	je	<addr>
               	movabsq	$0x3ff8000000000000, %r11 # imm = 0x3FF8000000000000
               	movq	%r11, %xmm1
               	vmulsd	%xmm0, %xmm1, %xmm0
               	retq
               	movabsq	$0x3f50624dd2f1a9fc, %r11 # imm = 0x3F50624DD2F1A9FC
               	movq	%r11, %xmm1
               	jmp	<addr>

<umax>:
               	cmpl	%esi, %edi
               	movq	%rsi, %rax
               	cmovaq	%rdi, %rax
               	retq

<pick_ne>:
               	ucomisd	%xmm1, %xmm0
               	movq	%rsi, %rax
               	cmovneq	%rdi, %rax
               	cmovpq	%rdi, %rax
               	retq

<pick_eq>:
               	ucomisd	%xmm1, %xmm0
               	movq	%rdi, %rax
               	cmovneq	%rsi, %rax
               	cmovpq	%rsi, %rax
               	retq

<pick_lt>:
               	comisd	%xmm0, %xmm1
               	movq	%rsi, %rax
               	cmovaq	%rdi, %rax
               	retq

<on_byte>:
               	cmpb	$0x0, (%rdi)
               	movq	%rdx, %rax
               	cmovneq	%rsi, %rax
               	retq

<on_int_zero>:
               	cmpl	$0x0, (%rdi)
               	movq	%rsi, %rax
               	cmovneq	%rdx, %rax
               	retq

<on_long>:
               	cmpq	$0x0, (%rdi)
               	movq	%rsi, %rax
               	cmovneq	%rdx, %rax
               	retq

<on_param>:
               	testl	%edi, %edi
               	movq	%rsi, %rax
               	cmovneq	%rdx, %rax
               	retq

<load_then_store>:
               	cmpb	$0x0, (%rdi)
               	movb	$0x0, (%rdi)
               	movq	%rdx, %rax
               	cmovneq	%rsi, %rax
               	retq

<main>:
               	subq	$0x68, %rsp
               	movl	$0x12, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x1, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x11, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x68, %rsp
               	retq
               	leaq	0x38(%rsp), %rdi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rdi)
               	movl	$0x8, %esi
               	movl	$0x3, %edx
               	callq	<addr>
               	cmpq	$0x3, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x68, %rsp
               	retq
               	leaq	0x38(%rsp), %rdi
               	movl	$0x8, %esi
               	movl	$0x4, %edx
               	callq	<addr>
               	cmpq	$0x5, %rax
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x68, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	movl	$0x1, %edi
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0
               	xorl	%edi, %edi
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	<rip>, %xmm0
               	ucomisd	%xmm0, %xmm1
               	jp	<addr>
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x68, %rsp
               	retq
               	movq	$0x0, 0x58(%rsp)
               	movsd	0x58(%rsp), %xmm1
               	movsd	0x58(%rsp), %xmm2
               	vdivsd	%xmm2, %xmm1, %xmm14
               	movsd	%xmm14, 0x8(%rsp)
               	movsd	<rip>, %xmm1
               	movl	$0x5, %edi
               	movl	$0x7, %esi
               	callq	<addr>
               	cmpq	$0x5, %rax
               	jne	<addr>
               	movsd	<rip>, %xmm0
               	movapd	%xmm0, %xmm1
               	movl	$0x5, %edi
               	movl	$0x7, %esi
               	callq	<addr>
               	cmpq	$0x7, %rax
               	jne	<addr>
               	movsd	<rip>, %xmm1
               	movsd	0x8(%rsp), %xmm0
               	movl	$0x5, %edi
               	movl	$0x7, %esi
               	callq	<addr>
               	cmpq	$0x5, %rax
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x68, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	movapd	%xmm0, %xmm1
               	movl	$0x5, %edi
               	movl	$0x7, %esi
               	callq	<addr>
               	cmpq	$0x5, %rax
               	jne	<addr>
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movl	$0x5, %edi
               	movl	$0x7, %esi
               	callq	<addr>
               	cmpq	$0x7, %rax
               	jne	<addr>
               	movsd	0x8(%rsp), %xmm0
               	movsd	0x8(%rsp), %xmm1
               	movl	$0x5, %edi
               	movl	$0x7, %esi
               	callq	<addr>
               	cmpq	$0x7, %rax
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x68, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movl	$0x5, %edi
               	movl	$0x7, %esi
               	callq	<addr>
               	cmpq	$0x5, %rax
               	jne	<addr>
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movl	$0x5, %edi
               	movl	$0x7, %esi
               	callq	<addr>
               	cmpq	$0x7, %rax
               	jne	<addr>
               	movsd	<rip>, %xmm1
               	movsd	0x8(%rsp), %xmm0
               	movl	$0x5, %edi
               	movl	$0x7, %esi
               	callq	<addr>
               	cmpq	$0x7, %rax
               	jne	<addr>
               	movsd	<rip>, %xmm0
               	movsd	0x8(%rsp), %xmm1
               	movl	$0x5, %edi
               	movl	$0x7, %esi
               	callq	<addr>
               	cmpq	$0x7, %rax
               	je	<addr>
               	movl	$0xe, %eax
               	addq	$0x68, %rsp
               	retq
               	leaq	0x10(%rsp), %rax
               	leaq	<rip>, %rcx
               	movzwq	(%rcx), %r10
               	movw	%r10w, (%rax)
               	leaq	0x18(%rsp), %rax
               	leaq	<rip>, %rcx
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	leaq	0x28(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	xorl	%ecx, %ecx
               	leaq	0x10(%rsp), %rax
               	leaq	(%rax,%rcx), %rdi
               	movq	%rcx, (%rsp)
               	movl	$0x5, %esi
               	movl	$0x7, %edx
               	callq	<addr>
               	movq	(%rsp), %rcx
               	movl	$0x5, %edx
               	movl	$0x7, %esi
               	testq	%rcx, %rcx
               	cmoveq	%rsi, %rdx
               	cmpq	%rdx, %rax
               	jne	<addr>
               	leaq	0x18(%rsp), %rax
               	movq	%rcx, %rdx
               	shlq	$0x2, %rdx
               	leaq	(%rax,%rdx), %rdi
               	movq	%rcx, (%rsp)
               	movl	$0x5, %esi
               	movl	$0x7, %edx
               	callq	<addr>
               	movq	(%rsp), %rcx
               	movl	$0x7, %edx
               	movl	$0x5, %esi
               	testq	%rcx, %rcx
               	cmoveq	%rsi, %rdx
               	cmpq	%rdx, %rax
               	jne	<addr>
               	leaq	0x28(%rsp), %rax
               	movq	%rcx, %rdx
               	shlq	$0x3, %rdx
               	leaq	(%rax,%rdx), %rdi
               	movq	%rcx, (%rsp)
               	movl	$0x5, %esi
               	movl	$0x7, %edx
               	callq	<addr>
               	movq	(%rsp), %rcx
               	movl	$0x7, %edx
               	movl	$0x5, %esi
               	testq	%rcx, %rcx
               	cmoveq	%rsi, %rdx
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movq	%rcx, %cs:(%rsp)
               	movq	%rcx, %rdi
               	movl	$0x5, %esi
               	movl	$0x7, %edx
               	callq	<addr>
               	movq	(%rsp), %rcx
               	movl	$0x7, %edx
               	movl	$0x5, %esi
               	testq	%rcx, %rcx
               	cmoveq	%rsi, %rdx
               	cmpq	%rdx, %rax
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x2, %ecx
               	jl	<addr>
               	movb	$0x3, 0x20(%rsp)
               	leaq	0x20(%rsp), %rdi
               	movl	$0x5, %esi
               	movl	$0x7, %edx
               	callq	<addr>
               	cmpq	$0x5, %rax
               	jne	<addr>
               	cmpb	$0x0, 0x20(%rsp)
               	je	<addr>
               	movl	$0x14, %eax
               	addq	$0x68, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x13, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x12, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x11, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x10, %eax
               	addq	$0x68, %rsp
               	retq
