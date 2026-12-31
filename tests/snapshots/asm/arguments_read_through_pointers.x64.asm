
arguments_read_through_pointers.x64:	file format elf64-x86-64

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

<of_schar>:
               	movsbq	%dil, %rdi
               	leal	0x1(%rdi), %eax
               	retq

<of_uchar>:
               	andl	$0xff, %edi
               	leal	0x1(%rdi), %eax
               	retq

<of_short>:
               	movswq	%di, %rdi
               	leal	0x1(%rdi), %eax
               	retq

<of_ushort>:
               	andl	$0xffff, %edi           # imm = 0xFFFF
               	leal	0x1(%rdi), %eax
               	retq

<of_int>:
               	movslq	%edi, %rdi
               	leaq	0x1(%rdi), %rax
               	retq

<of_uint>:
               	movl	%edi, %eax
               	incq	%rax
               	retq

<of_llong>:
               	leaq	-0x1(%rdi), %rax
               	retq

<of_float>:
               	cvtss2sd	%xmm0, %xmm0
               	vmulsd	<rip>, %xmm0, %xmm0 # <addr>
               	retq

<of_double>:
               	vdivsd	<rip>, %xmm0, %xmm0 # <addr>
               	retq

<of_bool>:
               	movl	$0x3, %eax
               	movl	$0x4, %ecx
               	testb	$-0x1, %dil
               	cmoveq	%rcx, %rax
               	retq

<of_pointer>:
               	leaq	0x1(%rdi), %rax
               	retq

<length_of>:
               	movq	%rdi, %rax
               	retq

<value_of>:
               	retq

<y_of>:
               	retq

<kind_of>:
               	andl	$0xff, %edi
               	movq	%rdi, %rax
               	retq

<weight_of>:
               	movswq	%di, %rax
               	retq

<sum>:
               	subq	$0x58, %rsp
               	movq	%rdi, (%rsp)
               	movq	%rsi, 0x10(%rsp)
               	movq	%rdx, 0x20(%rsp)
               	movq	%rcx, 0x30(%rsp)
               	movq	%r8, 0x40(%rsp)
               	vfmadd231sd	<rip>, %xmm1, %xmm0 # xmm0 = (xmm1 * mem) + xmm0
                                                # <addr>
               	vfmadd231sd	<rip>, %xmm2, %xmm0 # xmm0 = (xmm2 * mem) + xmm0
                                                # <addr>
               	vfmadd231sd	<rip>, %xmm3, %xmm0 # xmm0 = (xmm3 * mem) + xmm0
                                                # <addr>
               	vfmadd231sd	<rip>, %xmm4, %xmm0 # xmm0 = (xmm4 * mem) + xmm0
                                                # <addr>
               	vfmadd231sd	<rip>, %xmm5, %xmm0 # xmm0 = (xmm5 * mem) + xmm0
                                                # <addr>
               	movq	(%rsp), %rax
               	movsd	(%rax), %xmm1
               	vfmadd231sd	<rip>, %xmm1, %xmm0 # xmm0 = (xmm1 * mem) + xmm0
                                                # <addr>
               	movq	0x10(%rsp), %rax
               	movsd	(%rax), %xmm1
               	vfmadd231sd	<rip>, %xmm1, %xmm0 # xmm0 = (xmm1 * mem) + xmm0
                                                # <addr>
               	movq	0x20(%rsp), %rax
               	movsd	(%rax), %xmm1
               	vfmadd231sd	<rip>, %xmm1, %xmm0 # xmm0 = (xmm1 * mem) + xmm0
                                                # <addr>
               	movq	0x30(%rsp), %rax
               	movslq	(%rax), %rax
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rax, %xmm1
               	movq	0x40(%rsp), %rax
               	movss	(%rax), %xmm2
               	cvtss2sd	%xmm2, %xmm2
               	vfmadd213sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm0) + xmm2
               	addq	$0x58, %rsp
               	retq

<fib>:
               	cmpl	$0x2, %edi
               	jl	<addr>
               	subq	$0x18, %rsp
               	leal	-0x1(%rdi), %ecx
               	leal	-0x2(%rdi), %edx
               	movq	%rdx, (%rsp)
               	movq	%rcx, %rdi
               	callq	<addr>
               	movq	%rax, 0x8(%rsp)
               	movq	(%rsp), %rdx
               	movq	%rdx, %rdi
               	callq	<addr>
               	movq	%rax, %r10
               	movq	0x8(%rsp), %rax
               	addl	%r10d, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	%rdi, %rax
               	retq

<even>:
               	pushq	%rax
               	decl	%edi
               	cmpl	$-0x1, %edi
               	jne	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	callq	<addr>
               	jmp	<addr>

<odd>:
               	pushq	%rax
               	decl	%edi
               	cmpl	$-0x1, %edi
               	jne	<addr>
               	xorl	%eax, %eax
               	popq	%r11
               	retq
               	callq	<addr>
               	jmp	<addr>

<if_there>:
               	testl	%esi, %esi
               	je	<addr>
               	movl	(%rdi), %eax
               	retq
               	movq	$-0x1, %rax
               	jmp	<addr>

<either>:
               	movslq	%edi, %rdi
               	movswq	%si, %rsi
               	testl	%edx, %edx
               	movq	%rsi, %rax
               	cmovneq	%rdi, %rax
               	retq

<next_if>:
               	testl	%esi, %esi
               	je	<addr>
               	movl	0x4(%rdi), %eax
               	retq
               	movq	$-0x2, %rax
               	jmp	<addr>

<bump>:
               	movl	<rip>, %eax # <addr>
               	addl	$0xa, %eax
               	movl	%eax, <rip> # <addr>
               	retq

<before_a_call>:
               	pushq	%rax
               	movl	$0xa, %edi
               	callq	<addr>
               	imull	$0x64, %eax, %eax
               	addl	$0x3, %eax
               	popq	%r11
               	retq

<behind_a_call>:
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movl	$0xa, %edi
               	callq	<addr>
               	movl	(%rbx), %eax
               	popq	%rbx
               	retq

<behind_a_store>:
               	movl	$0x4d, (%rsi)
               	movl	(%rdi), %eax
               	retq

<in_a_loop>:
               	movl	(%rdi), %ecx
               	movl	(%rsi), %eax
               	incl	%eax
               	movl	%eax, (%rsi)
               	imull	$0xa, %ecx, %ecx
               	addl	(%rdi), %ecx
               	incl	%eax
               	movl	%eax, (%rsi)
               	imull	$0xa, %ecx, %ecx
               	movl	%ecx, %edx
               	addl	(%rdi), %edx
               	leal	0x1(%rax), %ecx
               	movl	%ecx, (%rsi)
               	imull	$0xa, %edx, %eax
               	addl	(%rdi), %eax
               	incl	%ecx
               	movl	%ecx, (%rsi)
               	retq

<restricted>:
               	movl	$0x5, (%rsi)
               	leal	0x5(%rdi), %eax
               	retq

<down>:
               	movslq	%esi, %rsi
               	xorl	%eax, %eax
               	testq	%rsi, %rsi
               	je	<addr>
               	decq	%rsi
               	incl	%eax
               	testq	%rsi, %rsi
               	jne	<addr>
               	addl	(%rdi), %eax
               	retq

<main>:
               	subq	$0xa8, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, 0x60(%rsp)
               	movslq	%edi, %rbx
               	movl	%ebx, 0x60(%rsp)
               	movq	$-0x64, %rdi
               	subl	%ebx, %edi
               	leal	0xc8(%rbx), %eax
               	movl	%eax, %ebp
               	andl	$0xff, %ebp
               	movq	$-0x7530, %rax          # imm = 0x8AD0
               	movl	%eax, %r14d
               	subl	%ebx, %r14d
               	leal	0xea60(%rbx), %eax
               	movl	%eax, %r15d
               	andl	$0xffff, %r15d          # imm = 0xFFFF
               	leal	-0x80000000(%rbx), %r13d
               	movl	$0xffffffff, %eax       # imm = 0xFFFFFFFF
               	movl	%eax, %r12d
               	subl	%ebx, %r12d
               	movabsq	$-0x8000000000000000, %r10 # imm = 0x8000000000000000
               	addq	%rbx, %r10
               	movq	%r10, 0x58(%rsp)
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rbx, %xmm0
               	vmulss	<rip>, %xmm0, %xmm14 # <addr>
               	movsd	%xmm14, 0x50(%rsp)
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rbx, %xmm0
               	vmulsd	<rip>, %xmm0, %xmm14 # <addr>
               	movsd	%xmm14, 0x48(%rsp)
               	testl	%ebx, %ebx
               	setg	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x40(%rsp)
               	callq	<addr>
               	movq	%rax, 0x38(%rsp)
               	movq	%rbp, %rdi
               	callq	<addr>
               	movq	%rax, %rbp
               	movq	%r14, %rdi
               	callq	<addr>
               	movq	%rax, %r14
               	movq	%r15, %rdi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%rbp, %rdx
               	movq	%r14, %rcx
               	leaq	<rip>, %rdi # <addr>
               	movq	0x38(%rsp), %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	%r13, %rdi
               	callq	<addr>
               	movq	%rax, %rbp
               	movq	%r12, %rdi
               	callq	<addr>
               	movq	%rax, %r14
               	movq	0x58(%rsp), %rdi
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%rbp, %rsi
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movsd	0x50(%rsp), %xmm0
               	callq	<addr>
               	movsd	%xmm0, 0x58(%rsp)
               	movsd	0x48(%rsp), %xmm0
               	callq	<addr>
               	movsd	%xmm0, 0x50(%rsp)
               	movq	0x40(%rsp), %rdi
               	callq	<addr>
               	movq	%rax, %rbp
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movq	%rax, %rdx
               	movsd	0x58(%rsp), %xmm0
               	movsd	0x50(%rsp), %xmm1
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x2, %al
               	callq	<addr>
               	movb	$0x61, 0xb0(%rsp)
               	leal	0x1(%rbx), %edi
               	movl	%edi, 0xb1(%rsp)
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, 0xb5(%rsp)
               	movb	$0x62, 0xbd(%rsp)
               	movq	$-0x7, %rax
               	subl	%ebx, %eax
               	movl	%eax, 0xbe(%rsp)
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rbx, %xmm0
               	vaddsd	<rip>, %xmm0, %xmm0 # <addr>
               	movsd	%xmm0, 0xc2(%rsp)
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rbx, %xmm0
               	vmulss	<rip>, %xmm0, %xmm14 # <addr>
               	movsd	%xmm14, 0x58(%rsp)
               	leal	0xfa(%rbx), %eax
               	movl	%eax, %ebp
               	andl	$0xff, %ebp
               	imull	$-0x5, %ebx, %r14d
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	0xb0(%rsp), %rax
               	imulq	$0xd, %rbx, %rcx
               	addq	%rcx, %rax
               	movl	0x1(%rax), %edi
               	callq	<addr>
               	movq	%rax, %r13
               	movsd	<rip>, %xmm0 # <addr>
               	callq	<addr>
               	movsd	%xmm0, 0x50(%rsp)
               	leaq	0xb0(%rsp), %rax
               	imulq	$0xd, %rbx, %rcx
               	addq	%rcx, %rax
               	movsd	0x5(%rax), %xmm0
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	0x50(%rsp), %xmm0
               	movq	%r15, %rsi
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x2, %al
               	callq	<addr>
               	movsd	0x58(%rsp), %xmm0
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm14
               	movsd	%xmm14, 0x58(%rsp)
               	movq	%rbp, %rdi
               	callq	<addr>
               	movq	%rax, %rbp
               	movq	%r14, %rdi
               	callq	<addr>
               	movq	%rax, %rdx
               	movsd	0x58(%rsp), %xmm0
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x1, %al
               	callq	<addr>
               	leaq	0x88(%rsp), %rax
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rbx, %xmm0
               	movsd	%xmm0, 0x88(%rsp)
               	leal	0x1(%rbx), %ecx
               	movslq	%ecx, %rcx
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rcx, %xmm1
               	movsd	%xmm1, 0x90(%rsp)
               	leal	0x2(%rbx), %ecx
               	movslq	%ecx, %rcx
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rcx, %xmm2
               	movsd	%xmm2, 0x98(%rsp)
               	leal	0x3(%rbx), %ecx
               	movslq	%ecx, %rcx
               	xorps	%xmm3, %xmm3
               	cvtsi2sd	%rcx, %xmm3
               	movsd	%xmm3, 0xa0(%rsp)
               	leal	0x4(%rbx), %ecx
               	movslq	%ecx, %rcx
               	xorps	%xmm4, %xmm4
               	cvtsi2sd	%rcx, %xmm4
               	movsd	%xmm4, 0xa8(%rsp)
               	leal	0x5(%rbx), %ecx
               	movslq	%ecx, %rcx
               	xorps	%xmm5, %xmm5
               	cvtsi2sd	%rcx, %xmm5
               	movsd	%xmm5, 0xb0(%rsp)
               	leal	0x6(%rbx), %ecx
               	movslq	%ecx, %rcx
               	xorps	%xmm6, %xmm6
               	cvtsi2sd	%rcx, %xmm6
               	movsd	%xmm6, 0xb8(%rsp)
               	leal	0x7(%rbx), %ecx
               	movslq	%ecx, %rcx
               	xorps	%xmm6, %xmm6
               	cvtsi2sd	%rcx, %xmm6
               	movsd	%xmm6, 0xc0(%rsp)
               	leal	0x8(%rbx), %ecx
               	movslq	%ecx, %rcx
               	xorps	%xmm6, %xmm6
               	cvtsi2sd	%rcx, %xmm6
               	movsd	%xmm6, 0xc8(%rsp)
               	movl	$0x3e800000, 0x70(%rsp) # imm = 0x3E800000
               	leaq	0x30(%rax), %rdi
               	leaq	0x38(%rax), %rsi
               	leaq	0x88(%rsp), %rax
               	leaq	0x40(%rax), %rdx
               	leaq	0x60(%rsp), %rcx
               	leaq	0x70(%rsp), %r8
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x1, %al
               	callq	<addr>
               	movl	0x60(%rsp), %eax
               	leal	0xe(%rax), %edi
               	leal	0x64(%rax), %ebx
               	callq	<addr>
               	movq	%rax, %rbp
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %r14
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%rbp, %rsi
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	0x60(%rsp), %ebx
               	movl	%ebx, 0x78(%rsp)
               	leal	0x1(%rbx), %eax
               	movl	%eax, 0x7c(%rsp)
               	cmpl	$0x1, %ebx
               	setg	%sil
               	movzbq	%sil, %rsi
               	xorl	%edi, %edi
               	callq	<addr>
               	movq	%rax, %rbp
               	leaq	0x78(%rsp), %rax
               	leaq	0x4(%rax), %rdi
               	movl	0x60(%rsp), %esi
               	callq	<addr>
               	movq	%rax, %r14
               	movl	0x60(%rsp), %esi
               	leaq	0x78(%rsp), %rdi
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	0x78(%rsp), %rax
               	leaq	0x4(%rax), %rdi
               	cmpl	$0x1, 0x60(%rsp)
               	setg	%sil
               	movzbq	%sil, %rsi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%rbp, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	0x60(%rsp), %edx
               	movl	0x7c(%rsp), %edi
               	movq	%rbx, %rsi
               	callq	<addr>
               	movq	%rax, %rbx
               	cmpl	$0x1, 0x60(%rsp)
               	setg	%dl
               	movzbq	%dl, %rdx
               	movl	<rip>, %edi # <addr>
               	movswq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movq	%rax, %rdx
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x3, %edi
               	movl	%edi, <rip> # <addr>
               	callq	<addr>
               	movq	%rax, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movq	%rax, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movq	%rax, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movq	%rax, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	<rip>, %edi # <addr>
               	leaq	0x78(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movslq	0x60(%rsp), %rax
               	shlq	$0x2, %rax
               	leaq	(%rcx,%rax), %rdi
               	movl	$0x3, %esi
               	callq	<addr>
               	movq	%rax, %rbx
               	leaq	<rip>, %rcx # <addr>
               	movslq	0x60(%rsp), %rax
               	shlq	$0x2, %rax
               	leaq	(%rcx,%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	movq	%rax, %rbp
               	leaq	<rip>, %rax # <addr>
               	leaq	0xc(%rax), %rdi
               	movl	0x60(%rsp), %esi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%rbx, %rsi
               	movq	%rbp, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x3, %ecx
               	movb	$0x0, %al
               	callq	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0xa8, %rsp
               	retq
